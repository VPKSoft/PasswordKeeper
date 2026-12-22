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

//! Checking who can use the shared directories.
//!
//! The server tells who has access, but it isn't trusted to decide it. Each permission and membership is signed by the
//! user who gave it. Everything starts from the user who created the directory or the group: only what they signed, or
//! someone they have made a manager signed, counts. A new version of a key starts again from its creator, who must have
//! been a manager of the version before it.
//!
//! The signatures also tell which public keys each user had, and the shared keys tell who created them. So the server
//! can't replace someone with itself, even on a device that hasn't seen them before.
//!
//! What the server can still do is to hide something, and to lie about someone the user has never shared anything with.
//! The first is noticed only if it would make something older than it was. For the second, the users can compare their
//! fingerprints.

use crate::{
    data::{SealedDirectory, SharedKey, Signer},
    keys::Vault,
    models::Bytes,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use uuid::Uuid;
use vault_crypto::{
    verify_membership, verify_permission, GroupPublicKey, KeyDigest, Membership, Permission,
    PermissionGrant, RecipientId, UserPublicKeys,
};

/// Everything the server tells about the access to the user's shared directories and groups.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct AccessState {
    pub(crate) directories: Vec<DirectoryAccess>,
    pub(crate) groups: Vec<GroupAccess>,
    pub(crate) users: Vec<PublicUser>,
}

/// The users and the groups that a directory can be shared with.
#[derive(Clone, Default, Deserialize)]
pub(crate) struct Recipients {
    pub(crate) groups: Vec<GroupAccess>,
    pub(crate) users: Vec<PublicUser>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryAccess {
    pub(crate) id: Uuid,
    pub(crate) access_revision: u64,
    pub(crate) needs_new_key: bool,
    pub(crate) key_versions: Vec<KeyCreator>,
    pub(crate) permissions: Vec<SignedPermission>,
    pub(crate) held_keys: Vec<HeldKey>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeyCreator {
    pub(crate) key_version: u32,
    pub(crate) created_by: Signer,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SignedPermission {
    pub(crate) key_version: u32,
    pub(crate) user_id: Option<Uuid>,
    pub(crate) group_id: Option<Uuid>,
    pub(crate) group_key_version: Option<u32>,
    pub(crate) permission: String,
    pub(crate) signature: Bytes,
    pub(crate) signed_by: Signer,
}

/// Tells that a user or a group has been given a version of a directory key.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HeldKey {
    pub(crate) key_version: u32,
    pub(crate) user_id: Option<Uuid>,
    pub(crate) group_id: Option<Uuid>,
    pub(crate) recipient_key_version: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupAccess {
    pub(crate) id: Uuid,
    pub(crate) name: String,
    pub(crate) is_deleted: bool,
    /// 0 before a manager of the group has taken it into use.
    pub(crate) key_version: u32,
    pub(crate) access_revision: u64,
    pub(crate) needs_new_key: bool,
    pub(crate) keys: Vec<GroupKeyInfo>,
    pub(crate) memberships: Vec<SignedMembership>,
    /// Those the server lets in. One without a signed membership is waiting for a manager's approval.
    pub(crate) members: Vec<GroupMemberInfo>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupKeyInfo {
    pub(crate) key_version: u32,
    pub(crate) kem_public_key: Bytes,
    pub(crate) signature: Bytes,
    pub(crate) created_by: Signer,
    pub(crate) held_by: Vec<Uuid>,
    /// The private key, encrypted for this user.
    pub(crate) share: Option<SharedKey>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SignedMembership {
    pub(crate) key_version: u32,
    pub(crate) user_id: Uuid,
    pub(crate) is_manager: bool,
    pub(crate) signature: Bytes,
    pub(crate) signed_by: Signer,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupMemberInfo {
    pub(crate) user_id: Uuid,
    pub(crate) is_manager: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicUser {
    pub(crate) id: Uuid,
    pub(crate) user_name: String,
    pub(crate) display_name: String,
    pub(crate) is_active: bool,
    pub(crate) keys: Vec<PublicKeys>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicKeys {
    pub(crate) version: u32,
    pub(crate) kem_public_key: Bytes,
    pub(crate) signing_public_key: Bytes,
    pub(crate) signature: Bytes,
}

/// What this device has seen first, and must not change after that.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Pins {
    /// A hash of the public keys of each user.
    users: BTreeMap<Uuid, String>,
    /// Who created each version of the key of a shared directory. New versions can only be added.
    pub(crate) directories: BTreeMap<Uuid, Vec<Uuid>>,
    /// The same for the groups.
    pub(crate) groups: BTreeMap<Uuid, Vec<Uuid>>,
}

/// The permission with the name the server uses.
pub(crate) fn parse_permission(name: &str) -> Option<Permission> {
    match name {
        "read" => Some(Permission::Read),
        "write" => Some(Permission::Write),
        "manage" => Some(Permission::Manage),
        _ => None,
    }
}

pub(crate) fn permission_name(permission: Permission) -> &'static str {
    match permission {
        Permission::Read => "read",
        Permission::Write => "write",
        Permission::Manage => "manage",
    }
}

pub(crate) struct TrustedUser<'a> {
    pub(crate) info: Option<&'a PublicUser>,
    keys: Vec<UserPublicKeys>,
    hash: String,
}

impl TrustedUser<'_> {
    pub(crate) fn latest_keys(&self) -> Option<&UserPublicKeys> {
        self.keys.last()
    }

    /// Only an active user can be given a key.
    pub(crate) fn is_active(&self) -> bool {
        self.info.is_none_or(|info| info.is_active)
    }
}

pub(crate) struct TrustedGroup<'a> {
    pub(crate) info: &'a GroupAccess,
    /// From the first version of the key to the latest.
    pub(crate) versions: Vec<GroupVersion>,
}

pub(crate) struct GroupVersion {
    pub(crate) creator: Uuid,
    pub(crate) key: GroupPublicKey,
    /// Who created this and the earlier versions, and the keys.
    pub(crate) history: KeyDigest,
    /// The approved members, and whether they are managers.
    pub(crate) members: BTreeMap<Uuid, bool>,
    /// Those a manager may have approved with other public keys than the server tells.
    pub(crate) unverified: Vec<Uuid>,
}

impl TrustedGroup<'_> {
    pub(crate) fn version(&self, version: u32) -> Option<&GroupVersion> {
        self.versions.get(index(version)?)
    }

    pub(crate) fn current(&self) -> Option<&GroupVersion> {
        self.versions.last()
    }
}

pub(crate) struct TrustedDirectory<'a> {
    pub(crate) info: &'a DirectoryAccess,
    /// From the first version of the key to the latest.
    pub(crate) versions: Vec<DirectoryVersion>,
}

pub(crate) struct DirectoryVersion {
    pub(crate) creator: Uuid,
    /// Who created this and the earlier versions of the key.
    pub(crate) history: KeyDigest,
    /// Those who may have been given access with other public keys than the server tells.
    pub(crate) unverified: Vec<RecipientId>,
    /// The accepted permissions. The same recipient can have several, and the highest of them counts.
    pub(crate) grants: Vec<(RecipientId, Permission)>,
    /// What each user can do, also through the groups.
    rights: HashMap<Uuid, Permission>,
}

impl TrustedDirectory<'_> {
    pub(crate) fn version(&self, version: u32) -> Option<&DirectoryVersion> {
        self.versions.get(index(version)?)
    }

    pub(crate) fn permission(&self, user_id: Uuid, version: u32) -> Option<Permission> {
        self.version(version)?.rights.get(&user_id).copied()
    }

    pub(crate) fn can(&self, user_id: Uuid, version: u32, needed: Permission) -> bool {
        self.permission(user_id, version)
            .is_some_and(|permission| permission >= needed)
    }

    /// The versions from the given one to the latest. Those who manage a later one also share the earlier keys.
    pub(crate) fn since(&self, version: u32) -> &[DirectoryVersion] {
        index(version)
            .and_then(|index| self.versions.get(index..))
            .unwrap_or_default()
    }

    pub(crate) fn can_share(&self, user_id: Uuid, version: u32) -> bool {
        self.since(version)
            .iter()
            .any(|version| version.rights.get(&user_id) == Some(&Permission::Manage))
    }
}

fn index(version: u32) -> Option<usize> {
    version.checked_sub(1)?.try_into().ok()
}

/// What is left of the server's answer after checking it.
pub(crate) struct Trust<'a> {
    pub(crate) user_id: Uuid,
    /// `None` if the keys aren't valid, or not the same as before.
    pub(crate) users: HashMap<Uuid, Option<TrustedUser<'a>>>,
    /// `None` if the versions of the key can't be trusted.
    pub(crate) groups: HashMap<Uuid, Option<TrustedGroup<'a>>>,
    pub(crate) directories: HashMap<Uuid, Option<TrustedDirectory<'a>>>,
}

impl<'a> Trust<'a> {
    pub(crate) fn new(
        vault: &Vault,
        pins: &Pins,
        state: &'a AccessState,
        recipients: Option<&'a Recipients>,
    ) -> Self {
        let mut trust = Self {
            user_id: vault.user_id(),
            users: HashMap::new(),
            groups: HashMap::new(),
            directories: HashMap::new(),
        };
        let more_users = recipients.iter().flat_map(|more| &more.users);
        for user in state.users.iter().chain(more_users) {
            let checked = check_user(user).filter(|checked| {
                let is_same = pins
                    .users
                    .get(&user.id)
                    .is_none_or(|hash| *hash == checked.hash);
                let is_same_as_other = match trust.users.get(&user.id) {
                    Some(Some(other)) => other.hash == checked.hash,
                    Some(None) => false,
                    None => true,
                };
                is_same && is_same_as_other
            });
            trust.users.insert(user.id, checked);
        }
        // The user's own keys never come from here
        let own = vault
            .key_pairs
            .iter()
            .map(|pair| pair.public_keys().clone())
            .collect();
        let info = trust.users.remove(&trust.user_id).flatten();
        trust.users.insert(
            trust.user_id,
            Some(TrustedUser {
                info: info.and_then(|user| user.info),
                hash: hash_keys(&own),
                keys: own,
            }),
        );

        // The latest information about a group, if it is in both
        let mut groups: HashMap<Uuid, &GroupAccess> = HashMap::new();
        let more_groups = recipients.iter().flat_map(|more| &more.groups);
        for group in state.groups.iter().chain(more_groups) {
            let latest = groups.entry(group.id).or_insert(group);
            if group.access_revision > latest.access_revision {
                *latest = group;
            }
        }
        for (id, group) in groups {
            let checked = trust.check_group(group, pins.groups.get(&id));
            trust.groups.insert(id, checked);
        }
        for directory in &state.directories {
            let checked = trust.check_directory(directory, pins.directories.get(&directory.id));
            trust.directories.insert(directory.id, checked);
        }
        trust.drop_unverified();
        trust
    }

    /// Stops trusting those whose public keys aren't the ones that something was signed for. Someone may have replaced
    /// them, so nothing may be given to them even if the user asks for it.
    fn drop_unverified(&mut self) {
        let mut users = BTreeSet::new();
        let mut groups = BTreeSet::new();
        for version in self.groups.values().flatten().flat_map(|g| &g.versions) {
            users.extend(&version.unverified);
        }
        for version in self
            .directories
            .values()
            .flatten()
            .flat_map(|d| &d.versions)
        {
            for recipient in &version.unverified {
                match recipient {
                    RecipientId::User(id) => users.insert(*id),
                    RecipientId::Group(id) | RecipientId::GroupKey(id, _) => groups.insert(*id),
                };
            }
        }
        for id in users {
            if id != self.user_id {
                self.users.insert(id, None);
            }
        }
        for id in groups {
            self.groups.insert(id, None);
        }
    }

    pub(crate) fn user(&self, id: Uuid) -> Option<&TrustedUser<'a>> {
        self.users.get(&id)?.as_ref()
    }

    pub(crate) fn group(&self, id: Uuid) -> Option<&TrustedGroup<'a>> {
        self.groups.get(&id)?.as_ref()
    }

    /// The access to a directory, if it belongs to the version of the key the directory has.
    pub(crate) fn directory(&self, directory: &SealedDirectory) -> Option<&TrustedDirectory<'a>> {
        let trusted = self.directories.get(&directory.id)?.as_ref()?;
        let is_same = usize::try_from(directory.key_version) == Ok(trusted.versions.len());
        (is_same && !directory.is_personal).then_some(trusted)
    }

    pub(crate) fn signer(&self, signer: &Signer) -> Option<&UserPublicKeys> {
        self.user(signer.user_id)?
            .keys
            .iter()
            .find(|keys| keys.version() == signer.key_version)
    }

    /// Adds what was accepted for the first time.
    pub(crate) fn add_to(&self, pins: &mut Pins) {
        for (id, user) in &self.users {
            if let Some(user) = user.as_ref().filter(|_| *id != self.user_id) {
                pins.users.insert(*id, user.hash.clone());
            }
        }
        for (id, group) in &self.groups {
            if let Some(group) = group {
                let creators = group.versions.iter().map(|version| version.creator);
                pins.groups.insert(*id, creators.collect());
            }
        }
        for (id, directory) in &self.directories {
            if let Some(directory) = directory {
                let creators = directory.versions.iter().map(|version| version.creator);
                pins.directories.insert(*id, creators.collect());
            }
        }
    }

    fn check_group(
        &self,
        info: &'a GroupAccess,
        pinned: Option<&Vec<Uuid>>,
    ) -> Option<TrustedGroup<'a>> {
        let mut versions: Vec<GroupVersion> = Vec::with_capacity(info.keys.len());
        for (version, key) in (1u32..).zip(&info.keys) {
            let creator = self.signer(&key.created_by)?;
            let creator_id = creator.user_id();
            let was_manager = versions
                .last()
                .is_none_or(|earlier| earlier.members.get(&creator_id) == Some(&true));
            if key.key_version != version || !was_manager {
                return None;
            }
            let public = GroupPublicKey::verify(
                info.id,
                version,
                &key.kem_public_key.0,
                creator,
                &key.signature.0,
            )
            .ok()?;
            let previous = versions.last().map(|earlier| &earlier.history);
            let history = KeyDigest::of_group(previous, &public, creator);
            let (members, unverified) = self.check_members(info, version, creator_id);
            versions.push(GroupVersion {
                creator: creator_id,
                key: public,
                history,
                members,
                unverified,
            });
        }
        let creators: Vec<_> = versions.iter().map(|version| version.creator).collect();
        let is_complete = usize::try_from(info.key_version) == Ok(versions.len());
        (is_complete && continues(&creators, pinned)).then_some(TrustedGroup { info, versions })
    }

    fn check_members(
        &self,
        info: &GroupAccess,
        version: u32,
        creator: Uuid,
    ) -> (BTreeMap<Uuid, bool>, Vec<Uuid>) {
        let mut members = BTreeMap::from([(creator, true)]);
        let mut unverified = Vec::new();
        let mut left: Vec<_> = info
            .memberships
            .iter()
            .filter(|membership| membership.key_version == version)
            .collect();
        // A manager may have been added by another one, so this continues for as long as there are new ones
        loop {
            let count = left.len();
            left.retain(|signed| {
                if members.get(&signed.signed_by.user_id) != Some(&true) {
                    return true;
                }
                let is_valid = |signer: &UserPublicKeys, keys: &UserPublicKeys| {
                    let membership = Membership {
                        group_id: info.id,
                        group_key_version: version,
                        user_id: signed.user_id,
                        user_keys: keys.digest(),
                        is_manager: signed.is_manager,
                    };
                    verify_membership(&membership, signer, &signed.signature.0).is_ok()
                };
                let signer = self.signer(&signed.signed_by);
                if signer.is_some_and(|signer| {
                    self.has_keys(signed.user_id, |keys| is_valid(signer, keys))
                }) {
                    *members.entry(signed.user_id).or_default() |= signed.is_manager;
                } else {
                    unverified.push(signed.user_id);
                }
                false
            });
            if left.len() == count {
                return (members, unverified);
            }
        }
    }

    fn check_directory(
        &self,
        info: &'a DirectoryAccess,
        pinned: Option<&Vec<Uuid>>,
    ) -> Option<TrustedDirectory<'a>> {
        let mut versions: Vec<DirectoryVersion> = Vec::with_capacity(info.key_versions.len());
        for (version, key) in (1u32..).zip(&info.key_versions) {
            let creator_keys = self.signer(&key.created_by)?;
            let creator = creator_keys.user_id();
            let was_manager = versions
                .last()
                .is_none_or(|earlier| earlier.rights.get(&creator) == Some(&Permission::Manage));
            if key.key_version != version || !was_manager {
                return None;
            }
            let previous = versions.last().map(|earlier| &earlier.history);
            let history = KeyDigest::of_directory(previous, info.id, version, creator_keys);
            versions.push(self.check_permissions(info, version, creator, history));
        }
        let creators: Vec<_> = versions.iter().map(|version| version.creator).collect();
        (!versions.is_empty() && continues(&creators, pinned))
            .then_some(TrustedDirectory { info, versions })
    }

    fn check_permissions(
        &self,
        info: &DirectoryAccess,
        version: u32,
        creator: Uuid,
        history: KeyDigest,
    ) -> DirectoryVersion {
        let mut checked = DirectoryVersion {
            creator,
            history,
            unverified: Vec::new(),
            grants: Vec::new(),
            rights: HashMap::from([(creator, Permission::Manage)]),
        };
        let mut left: Vec<_> = info
            .permissions
            .iter()
            .filter(|permission| permission.key_version == version)
            .collect();
        loop {
            let count = left.len();
            left.retain(|signed| {
                if checked.rights.get(&signed.signed_by.user_id) != Some(&Permission::Manage) {
                    return true;
                }
                let Some((recipient, permission)) = parse_signed(signed) else {
                    return false;
                };
                if !self.is_signed(info.id, signed, recipient, permission) {
                    checked.unverified.push(recipient);
                } else {
                    checked.grants.push((recipient, permission));
                    for user_id in self.members(recipient) {
                        let right = checked.rights.entry(user_id).or_insert(permission);
                        *right = permission.max(*right);
                    }
                }
                false
            });
            if left.len() == count {
                return checked;
            }
        }
    }

    /// Tells if a permission was signed for the public keys the recipient has according to the server.
    fn is_signed(
        &self,
        directory_id: Uuid,
        signed: &SignedPermission,
        recipient: RecipientId,
        permission: Permission,
    ) -> bool {
        let Some(signer) = self.signer(&signed.signed_by) else {
            return false;
        };
        let is_for = |recipient_keys| {
            let grant = PermissionGrant {
                directory_id,
                directory_key_version: signed.key_version,
                recipient,
                recipient_keys,
                permission,
            };
            verify_permission(&grant, signer, &signed.signature.0).is_ok()
        };
        match recipient {
            RecipientId::User(id) => self.has_keys(id, |keys| is_for(keys.digest())),
            RecipientId::GroupKey(id, version) => self
                .group(id)
                .and_then(|group| group.version(version))
                .is_some_and(|version| is_for(version.history)),
            RecipientId::Group(_) => false,
        }
    }

    /// Tells if any version of the user's keys is right.
    fn has_keys(&self, user_id: Uuid, is_right: impl Fn(&UserPublicKeys) -> bool) -> bool {
        self.user(user_id)
            .is_some_and(|user| user.keys.iter().any(is_right))
    }

    fn members(&self, recipient: RecipientId) -> Vec<Uuid> {
        match recipient {
            RecipientId::User(id) => vec![id],
            RecipientId::GroupKey(id, version) => self
                .group(id)
                .and_then(|group| group.version(version))
                .map(|version| version.members.keys().copied().collect())
                .unwrap_or_default(),
            // Doesn't tell which members, so it isn't used
            RecipientId::Group(_) => Vec::new(),
        }
    }
}

fn parse_signed(signed: &SignedPermission) -> Option<(RecipientId, Permission)> {
    let recipient = match (signed.user_id, signed.group_id, signed.group_key_version) {
        (Some(id), None, None) => RecipientId::User(id),
        (None, Some(id), Some(version)) => RecipientId::GroupKey(id, version),
        _ => return None,
    };
    Some((recipient, parse_permission(&signed.permission)?))
}

/// Tells if there are only new versions after those this device has already seen.
fn continues(creators: &[Uuid], pinned: Option<&Vec<Uuid>>) -> bool {
    pinned.is_none_or(|pinned| creators.starts_with(pinned))
}

fn check_user(info: &PublicUser) -> Option<TrustedUser<'_>> {
    let keys = info
        .keys
        .iter()
        .map(|keys| {
            UserPublicKeys::verify(
                info.id,
                keys.version,
                &keys.kem_public_key.0,
                &keys.signing_public_key.0,
                &keys.signature.0,
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let is_in_order = keys.is_sorted_by(|a, b| a.version() < b.version());
    (is_in_order && !keys.is_empty()).then(|| TrustedUser {
        info: Some(info),
        hash: hash_keys(&keys),
        keys,
    })
}

fn hash_keys(keys: &Vec<UserPublicKeys>) -> String {
    let mut hash = Sha256::new();
    for keys in keys {
        // The lengths are always the same
        hash.update(keys.version().to_be_bytes());
        hash.update(keys.kem_public_key());
        hash.update(keys.signing_public_key());
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
