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

using Microsoft.AspNetCore.Diagnostics.HealthChecks;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;

var builder = WebApplication.CreateBuilder(args);

// Docker passes the connection string as a file, so that it doesn't show in the container's settings
builder.Configuration.AddKeyPerFile("/run/secrets", optional: true);

builder.WebHost.ConfigureKestrel(options => options.AddServerHeader = false);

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
builder.Services.AddOpenApi();

var app = builder.Build();

app.UseExceptionHandler();
app.UseStatusCodePages();

if (app.Environment.IsDevelopment())
{
    app.MapOpenApi();
}

// "live" tells that the server runs, and "ready" that it can also use the database
app.MapHealthChecks("/health/live", new HealthCheckOptions { Predicate = _ => false });
app.MapHealthChecks("/health/ready", new HealthCheckOptions { Predicate = check => check.Tags.Contains("ready") });

app.Run();
