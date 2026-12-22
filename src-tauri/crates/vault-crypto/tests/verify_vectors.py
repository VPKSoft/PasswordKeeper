"""Opens tests/vectors.json without using the Rust library.

The formats are written here again from README.md, on top of other implementations of the
algorithms, so a mistake in either one shows up as a difference.

    pip install "cryptography>=51" argon2-cffi
    python verify_vectors.py
"""

import hashlib
import json
import pathlib
import struct
import unicodedata

from argon2.low_level import Type, hash_secret_raw
from cryptography.hazmat.primitives import hashes, hpke
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
from cryptography.hazmat.primitives.ciphers.aead import AESGCMSIV
from cryptography.hazmat.primitives.kdf.hkdf import HKDF

ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
RAW = json.loads(pathlib.Path(__file__).with_name("vectors.json").read_text("utf-8"))


def message(label, *parts):
    """Bytes get their length in front. Fixed-size parts come from uid, u8, u32 and u64."""
    out = b""
    for part in (b"PasswordKeeper/v1", label.encode(), *parts):
        out += part[0] if isinstance(part, tuple) else struct.pack(">Q", len(part)) + part
    return out


def uid(number):
    return (number.to_bytes(16, "big"),)


def u8(number):
    return (struct.pack(">B", number),)


def u32(number):
    return (struct.pack(">I", number),)


def u64(number):
    return (struct.pack(">Q", number),)


def data(*path):
    value = RAW
    for name in path:
        value = value[name]
    return bytes.fromhex(value)


def hkdf(key, salt, info, length):
    return HKDF(hashes.SHA512(), length, salt, info).derive(key)


def open_sealed(key, context, sealed):
    assert sealed[0] == 1
    salt, commitment, ciphertext = sealed[1:33], sealed[33:65], sealed[65:]
    output = hkdf(key, salt, message("seal", context), 76)
    assert output[44:] == commitment
    return AESGCMSIV(output[:32]).decrypt(output[32:44], ciphertext, context)


def unpad(padded):
    assert len(padded) % 256 == 0
    length = struct.unpack(">I", padded[:4])[0]
    assert not any(padded[4 + length :])
    return padded[4 : 4 + length]


def key_from_text(prefix, text):
    start, *groups = text.split("-")
    assert start == prefix
    number = 0
    for character in "".join(groups):
        number = number * 32 + ALPHABET.index(character)
    raw = number.to_bytes(35, "big")
    assert hashlib.sha256(message("key text", prefix.encode(), raw[:32])).digest()[:3] == raw[32:]
    return raw[:32]


def split_keys(source, secret):
    salt = message("derive keys", u8(source))
    return tuple(hkdf(secret, salt, message(label), 32) for label in ("auth key", "wrapping key"))


def open_share(seed, context, name, signer):
    wrapped = data(name, "wrapped_key")
    assert wrapped[0] == 1
    signer.verify(data(name, "signature"), message("signed key share", context, wrapped))
    suite = hpke.Suite(hpke.KEM.MLKEM768_X25519, hpke.KDF.HKDF_SHA512, hpke.AEAD.AES_256_GCM)
    return suite.decrypt(wrapped[1:], private_key(seed), info=context)


def private_key(seed):
    """Expands an X-Wing seed into its ML-KEM-768 and X25519 keys."""
    from cryptography.hazmat.primitives.asymmetric.mlkem import MLKEM768PrivateKey
    from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey

    expanded = hashlib.shake_256(seed).digest(96)
    return hpke.MLKEM768X25519PrivateKey(
        MLKEM768PrivateKey.from_seed_bytes(expanded[:64]), X25519PrivateKey.from_private_bytes(expanded[64:])
    )


def public_bytes(seed):
    from cryptography.hazmat.primitives.asymmetric.mlkem import MLKEM768PrivateKey
    from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey

    expanded = hashlib.shake_256(seed).digest(96)
    return (
        MLKEM768PrivateKey.from_seed_bytes(expanded[:64]).public_key().public_bytes_raw()
        + X25519PrivateKey.from_private_bytes(expanded[64:]).public_key().public_bytes_raw()
    )


# The password and the account key
password = unicodedata.normalize("NFKC", RAW["password"]).encode()
argon = hash_secret_raw(password, b"\x5a" * 32, 3, 64 * 1024, 4, 32, Type.ID)
auth_key, wrapping_key = split_keys(1, argon + key_from_text("PKA", RAW["account_key"]))
assert auth_key == data("auth_key")
user_key = open_sealed(wrapping_key, message("user key", uid(1), u8(1)), data("wrapped_user_key"))

# The recovery key
auth_key, wrapping_key = split_keys(2, key_from_text("PKR", RAW["recovery_key"]))
assert auth_key == data("recovery_auth_key")
assert user_key == open_sealed(wrapping_key, message("user key", uid(1), u8(2)), data("recovery_wrapped_user_key"))

# The user's own keys
seeds = open_sealed(user_key, message("user private keys", uid(1), u32(1)), data("wrapped_private_keys"))
kem_seed, signing_seed = seeds[:32], seeds[32:]
kem_public, signing_public = public_bytes(kem_seed), data("signing_public_key")
assert kem_public == data("kem_public_key")
assert Ed25519PrivateKey.from_private_bytes(signing_seed).public_key().public_bytes_raw() == signing_public
signer = Ed25519PublicKey.from_public_bytes(signing_public)
signer.verify(data("public_keys_signature"), message("user public keys", uid(1), u32(1), kem_public, signing_public))
digest = hashlib.sha512(message("fingerprint", uid(1), kem_public, signing_public)).digest()
numbers = [int.from_bytes(digest[i : i + 5], "big") % 100_000 for i in range(0, 40, 5)]
assert " ".join(f"{number:05}" for number in numbers) == RAW["fingerprint"]

# The group and the directory
by_owner = (uid(1), u32(1))
owner_keys = hashlib.sha512(message("user keys digest", uid(1), u32(1), kem_public, signing_public)).digest()
group_public = data("group_public_key")
signer.verify(data("group_public_key_signature"), message("group public key", uid(4), u32(1), group_public, *by_owner))
group_history = hashlib.sha512(
    message("group key history", uid(4), u32(1), b"", owner_keys, group_public)
).digest()
context = message("group private key", uid(4), u32(1), u8(1), uid(1), u32(1), *by_owner, group_history)
group_seed = open_share(kem_seed, context, "group_key_share", signer)
assert public_bytes(group_seed) == group_public
directory_history = hashlib.sha512(message("directory key history", uid(5), u32(1), b"", owner_keys)).digest()
context = message("directory key", uid(5), u32(1), u8(2), uid(4), u32(1), *by_owner, directory_history)
directory_key = open_share(group_seed, context, "directory_key_share", signer)

# The contents
context = message("entry", uid(5), u32(1), uid(6), u64(7), *by_owner)
wrapped, content = data("entry", "wrapped_key"), data("entry", "content")
signer.verify(data("entry", "signature"), message("signed entry", context, wrapped, content))
entry = unpad(open_sealed(open_sealed(directory_key, context, wrapped), context, content))
assert json.loads(entry) == {"name": "Example ä", "password": "made up"}
context = message("directory properties", uid(5), u32(1), u64(2), *by_owner)
content = data("properties", "content")
signer.verify(data("properties", "signature"), message("signed directory properties", context, content))
assert unpad(open_sealed(directory_key, context, content)) == b"Work"
assert unpad(open_sealed(user_key, message("user settings", uid(1), u64(3)), data("settings"))) == b"{}"
permission = message("permission", uid(5), u32(1), u8(2), uid(4), group_history, u8(2), *by_owner)
signer.verify(data("permission_signature"), permission)
permission = message("permission", uid(5), u32(1), u8(3), uid(4), u32(3), group_history, u8(2), *by_owner)
signer.verify(data("group_key_permission_signature"), permission)
membership = message("group membership", uid(4), u32(3), uid(2), owner_keys, u8(1), *by_owner)
signer.verify(data("membership_signature"), membership)

print("All values match")
