<#
.SYNOPSIS
Sets up the PasswordKeeper server and its database.
.DESCRIPTION
Without parameters, creates the database in the PostgreSQL of this computer, updates its tables with
Flyway and stores the connection string in the .NET user secrets, outside the repository. Run it again
to update the tables after getting new migrations. Each run changes the passwords of the two database
users, so restart the server afterwards.

psql asks for the password of the PostgreSQL superuser, unless it is in pgpass.conf or PGPASSWORD.
.PARAMETER Docker
Creates the passwords and starts everything with Docker Compose instead.
.PARAMETER Network
With Docker, also accepts connections from other computers of the local network. This is remembered for
the next time.
.PARAMETER Domain
With Docker, also accepts connections from the internet to this address, such as passwords.example.com,
and gets a certificate for it. The address is remembered for the next time.
.PARAMETER Test
Also creates the database for the automatic tests.
#>
[CmdletBinding()]
param(
    [switch]$Docker,
    [switch]$Network,
    [ValidatePattern('^[A-Za-z0-9.-]+$')]
    [string]$Domain,
    [switch]$Test,
    [string]$HostName = 'localhost',
    [int]$Port = 5432,
    [string]$AdminUser = 'postgres'
)

$ErrorActionPreference = 'Stop'
$database = Join-Path $PSScriptRoot 'database'

function New-Password {
    $bytes = New-Object byte[] 32
    $generator = [Security.Cryptography.RandomNumberGenerator]::Create()
    $generator.GetBytes($bytes)
    $generator.Dispose()
    # Only letters and numbers, so the password needs no quoting anywhere
    [BitConverter]::ToString($bytes).Replace('-', '').ToLowerInvariant()
}

function Assert-Success([string]$step) {
    if ($LASTEXITCODE -ne 0) { throw "$step failed (exit code $LASTEXITCODE)." }
}

# Uses the installed Flyway, or downloads it to .tools
function Get-Flyway {
    $installed = Get-Command flyway -ErrorAction SilentlyContinue
    if ($installed) { return $installed.Source }

    $line = Get-Content (Join-Path $database 'flyway-downloads.txt') | Where-Object { $_ -like '*windows-x64.zip' }
    $checksum, $file = $line -split '\s+'
    $version = [regex]::Match($file, '\d+\.\d+\.\d+').Value
    $tools = Join-Path $PSScriptRoot '.tools'
    $flyway = Join-Path $tools "flyway-$version\flyway.cmd"
    if (-not (Test-Path $flyway)) {
        Write-Host "Downloading Flyway $version (about 375 MB)..."
        New-Item -ItemType Directory -Force $tools | Out-Null
        $archive = Join-Path $tools $file
        # The progress bar makes the download many times slower
        $ProgressPreference = 'SilentlyContinue'
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest "https://github.com/flyway/flyway/releases/download/flyway-$version/$file" -OutFile $archive -UseBasicParsing
        if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $checksum) {
            Remove-Item $archive
            throw 'The checksum of the Flyway download is wrong.'
        }
        Expand-Archive $archive $tools -Force
        Remove-Item $archive
    }
    $flyway
}

function Get-Psql {
    $installed = Get-Command psql -ErrorAction SilentlyContinue
    if ($installed) { return $installed.Source }
    # The PostgreSQL installer doesn't add psql to the path
    $found = Get-ChildItem "$env:ProgramFiles\PostgreSQL\*\bin\psql.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [int]$_.Directory.Parent.Name } | Select-Object -Last 1
    if (-not $found) {
        throw 'PostgreSQL was not found. Install it with: winget install --interactive PostgreSQL.PostgreSQL.18'
    }
    $found.FullName
}

function Get-ConnectionString([string]$name, [string]$password) {
    "Host=$HostName;Port=$Port;Database=$name;Username=password_keeper_app;Password=$password"
}

if ($Domain -and -not $Docker) { throw 'Use -Domain together with -Docker.' }
if ($Network -and (-not $Docker -or $Domain)) { throw 'Use -Network together with -Docker, and without -Domain.' }
# These can't have a certificate that other computers trust
if ($Domain -and ($Domain -notmatch '\.[a-z][a-z0-9-]*$' -or $Domain -match '\.(local|internal|localhost|home\.arpa)$')) {
    throw "$Domain isn't an address on the internet. For a local network, use -Network instead."
}

if ($Docker) {
    if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
        throw 'Docker was not found. Install it first: https://docs.docker.com/get-started/get-docker/'
    }
    docker compose version | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw 'The Compose plugin of Docker is missing. Install it first: https://docs.docker.com/compose/install/'
    }
    $secrets = Join-Path $PSScriptRoot 'secrets'
    # The database keeps the passwords it was created with, so existing ones are not replaced
    if (-not (Test-Path (Join-Path $secrets 'app_connection_string'))) {
        New-Item -ItemType Directory -Force $secrets | Out-Null
        $app = New-Password
        $files = [ordered]@{
            postgres_password = New-Password
            owner_password = New-Password
            app_password = $app
            app_connection_string = "Host=db;Database=password_keeper;Username=password_keeper_app;Password=$app"
        }
        foreach ($name in $files.Keys) {
            [IO.File]::WriteAllText((Join-Path $secrets $name), $files[$name])
        }
    }
    if ($Domain) {
        # Docker Compose reads this file by itself
        [IO.File]::WriteAllText((Join-Path $PSScriptRoot '.env'),
            "COMPOSE_PROFILES=https`nPASSWORD_KEEPER_DOMAIN=$Domain`n")
    }
    elseif ($Network) {
        [IO.File]::WriteAllText((Join-Path $PSScriptRoot '.env'), "PASSWORD_KEEPER_BIND=0.0.0.0`n")
    }
    docker compose --project-directory $PSScriptRoot up --detach --build
    Assert-Success 'Docker Compose'
    $serverPort = if ($env:PASSWORD_KEEPER_PORT) { $env:PASSWORD_KEEPER_PORT } else { 8443 }
    Write-Host "The server is running at https://localhost:$serverPort"
    if ($Network) { Write-Host 'Other computers can use the name or the IP address of this computer instead of localhost' }
    if ($Domain) { Write-Host "Other computers can use https://$Domain" }
    Write-Host 'The server code and the code for creating the admin account are in the log: docker compose logs server'
    return
}

$psql = Get-Psql
$flyway = Get-Flyway
$ownerPassword = New-Password
$appPassword = New-Password

$names = @('password_keeper')
if ($Test) { $names += 'password_keeper_test' }

foreach ($name in $names) {
    Write-Host "Setting up the database $name..."
    # Sent through standard input, so that the passwords don't show in the process list
    $sql = "\set database_name $name`n\set owner_password '$ownerPassword'`n\set app_password '$appPassword'`n" +
        [IO.File]::ReadAllText((Join-Path $database 'create_database.psql'))
    $sql | & $psql -X -q -v ON_ERROR_STOP=1 -h $HostName -p $Port -U $AdminUser -d postgres
    Assert-Success 'Creating the database'

    $env:FLYWAY_URL = "jdbc:postgresql://${HostName}:$Port/$name"
    $env:FLYWAY_USER = 'password_keeper_owner'
    $env:FLYWAY_PASSWORD = $ownerPassword
    try {
        & $flyway "-workingDirectory=$database" migrate
        Assert-Success 'Flyway'
    }
    finally {
        Remove-Item Env:FLYWAY_URL, Env:FLYWAY_USER, Env:FLYWAY_PASSWORD
    }
}

@{ 'ConnectionStrings:PasswordKeeper' = Get-ConnectionString 'password_keeper' $appPassword } |
    ConvertTo-Json | dotnet user-secrets set --id password-keeper-server | Out-Null
Assert-Success 'Storing the connection string'
if ($Test) {
    @{ 'ConnectionStrings:PasswordKeeperTest' = Get-ConnectionString 'password_keeper_test' $appPassword } |
        ConvertTo-Json | dotnet user-secrets set --id password-keeper-server-tests | Out-Null
    Assert-Success 'Storing the test connection string'
}

Write-Host 'Done. Start the server with: dotnet run --project server/src/PasswordKeeper.Server'
