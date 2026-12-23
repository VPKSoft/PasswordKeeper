/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

using System.Security.Authentication;
using System.Text.Json.Serialization;
using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Diagnostics.HealthChecks;
using Microsoft.AspNetCore.HttpOverrides;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Options;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Endpoints;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

var builder = WebApplication.CreateBuilder(args);

// Docker passes the connection string as a file, so that it doesn't show in the container's settings
builder.Configuration.AddKeyPerFile("/run/secrets", optional: true);

// ASP.NET Core would otherwise use an address without encryption
string[] addressSettings = ["urls", "http_ports", "https_ports", "Kestrel:Endpoints"];
if (!addressSettings.Any(name => builder.Configuration.GetSection(name).Exists()))
{
    builder.WebHost.UseUrls("https://localhost:8443");
}

// With a certificate from a certificate authority, the app needs no server code
var hasOwnCertificate = builder.Configuration.GetSection("Kestrel:Certificates:Default").Exists();

builder.WebHost.ConfigureKestrel(options =>
{
    options.AddServerHeader = false;
    options.Limits.MaxRequestBodySize = 1024 * 1024;
    // Read only when the server starts, so that tools can start the app without creating a key
    var certificate = hasOwnCertificate ? null : options.ApplicationServices.GetRequiredService<ServerKey>().Certificate;
    options.ConfigureHttpsDefaults(https =>
    {
        https.SslProtocols = SslProtocols.Tls13;
        https.ServerCertificate = certificate;
    });
});
builder.Services.Configure<ServerKeyOptions>(builder.Configuration.GetSection("ServerKey"));
builder.Services.AddSingleton(services =>
    ServerKey.Load(services.GetRequiredService<IOptions<ServerKeyOptions>>().Value, TimeProvider.System));
if (!hasOwnCertificate)
{
    builder.Services.AddHostedService<ServerCodeLog>();
}

// The connection string is read when a context is created, so tools can start the app without it
builder.Services.AddDbContext<PasswordKeeperContext>((services, options) =>
    options.UseNpgsql(services.GetRequiredService<IConfiguration>().GetConnectionString("PasswordKeeper")
        ?? throw new InvalidOperationException(
            "The connection string is missing. Run setup.ps1 or setup.sh in the server folder first.")));

// Reading the roles shows that the database answers and that its tables have been created
builder.Services.AddHealthChecks()
    .AddDbContextCheck<PasswordKeeperContext>(
        customTestQuery: (context, cancellationToken) => context.Roles.AnyAsync(cancellationToken),
        tags: ["ready"]);

builder.Services.AddProblemDetails();
builder.Services.AddValidation();
builder.Services.AddOpenApi();
builder.Services.ConfigureHttpJsonOptions(options =>
    options.SerializerOptions.UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow);

builder.Services.AddSingleton(TimeProvider.System);
builder.Services.AddSingleton<SetupCode>();
builder.Services.AddSingleton<PreloginDecoy>();
builder.Services.AddSingleton<SignInLimiter>();
builder.Services.Configure<SignInLimits>(builder.Configuration.GetSection("SignInLimits"));
builder.Services.Configure<VaultHistory>(builder.Configuration.GetSection("VaultHistory"));
builder.Services.AddScoped<SessionService>();
builder.Services.AddHostedService<AccountMaintenance>();

builder.Services.AddAuthentication(SessionAuthenticationHandler.SchemeName)
    .AddScheme<AuthenticationSchemeOptions, SessionAuthenticationHandler>(SessionAuthenticationHandler.SchemeName, null);
builder.Services.AddAuthorizationBuilder()
    // An endpoint without any settings needs signing in, so forgetting them doesn't open it to everyone
    .SetFallbackPolicy(new AuthorizationPolicyBuilder().RequireAuthenticatedUser().Build())
    .AddPolicy(Policies.Admin, policy => policy.RequireRole(Roles.Admin))
    .AddPolicy(Policies.Vault, policy => policy.RequireRole(Roles.Manager, Roles.Member));

// Set by compose.yaml, where only the HTTPS proxy and this computer can connect to the server
var isBehindProxy = builder.Configuration.GetValue<bool>("BehindProxy");
if (isBehindProxy)
{
    builder.Services.Configure<ForwardedHeadersOptions>(options =>
    {
        options.ForwardedHeaders = ForwardedHeaders.XForwardedFor | ForwardedHeaders.XForwardedProto;
        options.KnownIPNetworks.Clear();
        options.KnownProxies.Clear();
    });
}

var app = builder.Build();

if (isBehindProxy)
{
    app.UseForwardedHeaders();
}

app.UseExceptionHandler();
app.UseStatusCodePages();
app.UseWhen(http => http.Request.Path.StartsWithSegments("/api"), branch =>
{
    branch.UseHttpsRequirement();
    branch.Use((http, next) =>
    {
        http.Response.Headers.CacheControl = "no-store";
        return next(http);
    });
});
app.UseAuthentication();
app.UseAuthorization();

if (app.Environment.IsDevelopment())
{
    app.MapOpenApi().AllowAnonymous();
}

// "live" tells that the server runs, and "ready" that it can also use the database
app.MapHealthChecks("/health/live", new HealthCheckOptions { Predicate = _ => false }).AllowAnonymous();
app.MapHealthChecks("/health/ready", new HealthCheckOptions { Predicate = check => check.Tags.Contains("ready") })
    .AllowAnonymous();

var api = app.MapGroup("/api");
api.MapJoinEndpoints();
api.MapAuthEndpoints();
api.MapMeEndpoints();
api.MapAdminEndpoints();
api.MapDirectoryEndpoints();
api.MapEntryEndpoints();
api.MapSharingEndpoints();
api.MapGroupEndpoints();

app.Run();
