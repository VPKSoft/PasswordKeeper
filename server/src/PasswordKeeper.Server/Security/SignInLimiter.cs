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

using System.Net;
using System.Net.Sockets;
using System.Threading.RateLimiting;
using Microsoft.Extensions.Options;

namespace PasswordKeeper.Server.Security;

/// <summary>
/// How many attempts are allowed, from the "SignInLimits" section of the configuration.
/// </summary>
public sealed class SignInLimits
{
    /// <summary>
    /// Requests without signing in, from one address in a minute.
    /// </summary>
    public int PerAddress { get; set; } = 30;

    /// <summary>
    /// Attempts to sign in as one user from one address in a minute. Other addresses are counted apart, as otherwise
    /// anyone could keep a user from signing in.
    /// </summary>
    public int PerUser { get; set; } = 10;
}

/// <summary>
/// Limits how often anyone can try to sign in.
/// </summary>
public sealed class SignInLimiter(IOptions<SignInLimits> limits) : IDisposable
{
    private readonly PartitionedRateLimiter<string> _byAddress = CreateLimiter(limits.Value.PerAddress);
    private readonly PartitionedRateLimiter<string> _byUser = CreateLimiter(limits.Value.PerUser);

    private static PartitionedRateLimiter<string> CreateLimiter(int permitsPerMinute) =>
        PartitionedRateLimiter.Create<string, string>(key => RateLimitPartition.GetSlidingWindowLimiter(key,
            _ => new SlidingWindowRateLimiterOptions
            {
                PermitLimit = permitsPerMinute,
                Window = TimeSpan.FromMinutes(1),
                SegmentsPerWindow = 6,
            }));

    /// <summary>
    /// Counts a request from an address, and tells if it is allowed.
    /// </summary>
    public bool TryEnter(IPAddress? address)
    {
        using var lease = _byAddress.AttemptAcquire(GetKey(address));
        return lease.IsAcquired;
    }

    /// <summary>
    /// Counts an attempt to sign in as a user, and tells if it is allowed.
    /// </summary>
    public bool TryEnter(IPAddress? address, string userName)
    {
        using var lease = _byUser.AttemptAcquire($"{GetKey(address)} {userName}");
        return lease.IsAcquired;
    }

    // One IPv6 customer usually has a whole /64 network, so its addresses count as one
    private static string GetKey(IPAddress? address)
    {
        if (address is null)
        {
            return "unknown";
        }

        if (address.IsIPv4MappedToIPv6)
        {
            address = address.MapToIPv4();
        }

        return address.AddressFamily == AddressFamily.InterNetworkV6
            ? Convert.ToHexString(address.GetAddressBytes(), 0, 8)
            : address.ToString();
    }

    public void Dispose()
    {
        _byAddress.Dispose();
        _byUser.Dispose();
    }
}
