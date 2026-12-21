<#
.SYNOPSIS
Generates the EF Core entities from the database. Run after setup.ps1 when a migration has been added.
#>
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$environment = $env:ASPNETCORE_ENVIRONMENT
try {
    dotnet tool restore
    if ($LASTEXITCODE -ne 0) { throw 'Installing dotnet-ef failed.' }
    # dotnet-ef can't read projects whose packages haven't been restored
    dotnet restore PasswordKeeper.slnx
    if ($LASTEXITCODE -ne 0) { throw 'Restoring the packages failed.' }

    $started = Get-Date

    # The connection string is in the user secrets, which are only read in development
    $env:ASPNETCORE_ENVIRONMENT = 'Development'
    dotnet ef dbcontext scaffold 'Name=ConnectionStrings:PasswordKeeper' Npgsql.EntityFrameworkCore.PostgreSQL `
        --project src/PasswordKeeper.Data --startup-project src/PasswordKeeper.Server `
        --schema password_keeper --context PasswordKeeperContext --context-dir Context --output-dir Entities `
        --no-onconfiguring --force
    if ($LASTEXITCODE -ne 0) { throw 'Scaffolding failed.' }

    # Files that were not written again belong to tables that no longer exist
    Get-ChildItem src/PasswordKeeper.Data/Entities -Filter *.cs |
        Where-Object { $_.LastWriteTime -lt $started } | Remove-Item

    # EF Core adds a byte order mark, and on Windows CRLF line endings, but the repository uses neither
    foreach ($file in Get-ChildItem src/PasswordKeeper.Data/Context, src/PasswordKeeper.Data/Entities -Filter *.cs) {
        $text = [IO.File]::ReadAllText($file.FullName).Replace("`r`n", "`n")
        [IO.File]::WriteAllText($file.FullName, $text)
    }
}
finally {
    $env:ASPNETCORE_ENVIRONMENT = $environment
    Pop-Location
}
