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

//! Changing who can use the shared directories and the groups.
//!
//! Removing someone always makes a new key, which they don't get. Everything saved after that is encrypted with it.

use crate::{
    access::{parse_permission, permission_name, Recipients, Trust, TrustedUser},
    data::{directory_not_found, parse_id, ChangeRequest, Opener, SealedDirectory, SyncedData},
    error::codes,
    keys::Vault,
    models::{
        AccessGrant, Bytes, DirectoryAccessInfo, GroupMember, KnownUser, OpenedGroup, ShareTargets,
    },
    Error, Result,
};
use serde::Serialize;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use uuid::Uuid;
use vault_crypto::{
    seal_directory_properties, share_directory_key, share_group_key, sign_membership,
    sign_permission, DirectoryKey, GroupKeyPair, KeyDigest, Membership, Permission,
    PermissionGrant, PublicRecipient, RecipientId, UserPublicKeys,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryAccessChange {
    access_revision: u64,
    key_version: u32,
    signed_by_key_version: u32,
    new_key: Option<NewDirectoryKey>,
    permissions: Vec<NewPermission>,
    keys: Vec<NewSharedKey>,
}

#[derive(Serialize)]
struct NewDirectoryKey {
    revision: u64,
    properties: Bytes,
    signature: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewPermission {
    user_id: Option<Uuid>,
    group_id: Option<Uuid>,
    group_key_version: Option<u32>,
    permission: &'static str,
    signature: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewSharedKey {
    key_version: u32,
    user_id: Option<Uuid>,
    group_id: Option<Uuid>,
    recipient_key_version: u32,
    wrapped_key: Bytes,
    signature: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewGroup {
    pub(crate) id: Uuid,
    name: String,
    signed_by_key_version: u32,
    key: NewGroupKey,
    membership_signature: Bytes,
    share: NewGroupKeyShare,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupAccessChange {
    access_revision: u64,
    key_version: u32,
    signed_by_key_version: u32,
    new_key: Option<NewGroupKey>,
    members: Vec<NewMembership>,
    keys: Vec<NewGroupKeyShare>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewGroupKey {
    kem_public_key: Bytes,
    signature: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewMembership {
    user_id: Uuid,
    is_manager: bool,
    signature: Bytes,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewGroupKeyShare {
    user_id: Uuid,
    recipient_key_version: u32,
    wrapped_key: Bytes,
    signature: Bytes,
}

/// Something a manager's app does by itself.
pub(crate) enum Upkeep {
    Group(Uuid, GroupAccessChange),
    Directory(Uuid, DirectoryAccessChange),
}

/// Who a permission is for. A group is always meant as it is now.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Recipient {
    User(Uuid),
    Group(Uuid),
}

/// What each user and group should be able to do.
pub(crate) type WantedAccess = BTreeMap<Recipient, Permission>;

/// The members a group should have, and whether they are managers.
pub(crate) type WantedMembers = BTreeMap<Uuid, bool>;

fn invalid(message: &str) -> Error {
    Error::new(codes::INVALID_REQUEST, message)
}

fn not_trusted() -> Error {
    Error::new(
        codes::ACCESS_NOT_TRUSTED,
        "The access information from the server can't be trusted.",
    )
}

pub(crate) fn group_not_found() -> Error {
    Error::new(codes::GROUP_NOT_FOUND, "There is no such group.")
}

pub(crate) fn parse_access(grants: &[AccessGrant]) -> Result<WantedAccess> {
    let mut wanted = WantedAccess::new();
    for grant in grants {
        let recipient = match (&grant.user_id, &grant.group_id) {
            (Some(id), None) => Recipient::User(parse_id(id)?),
            (None, Some(id)) => Recipient::Group(parse_id(id)?),
            _ => return Err(invalid("A permission is for either a user or a group.")),
        };
        let permission = parse_permission(&grant.permission)
            .ok_or_else(|| invalid("There is no such permission."))?;
        if wanted.insert(recipient, permission).is_some() {
            return Err(invalid("The same recipient is there twice."));
        }
    }
    Ok(wanted)
}

pub(crate) fn parse_members(members: &[GroupMember]) -> Result<WantedMembers> {
    let mut wanted = WantedMembers::new();
    for member in members {
        if wanted
            .insert(parse_id(&member.user_id)?, member.is_manager)
            .is_some()
        {
            return Err(invalid("The same member is there twice."));
        }
    }
    Ok(wanted)
}

/// Gets a user who can be given something. Fails if the keys aren't the same as before, as someone could be listening.
fn find_user<'t, 'a>(trust: &'t Trust<'a>, id: Uuid) -> Result<&'t TrustedUser<'a>> {
    match trust.users.get(&id) {
        Some(Some(user)) => Ok(user),
        Some(None) => Err(key_changed()),
        None => Err(Error::new(
            codes::RECIPIENT_NOT_FOUND,
            "There is no such user.",
        )),
    }
}

fn key_changed() -> Error {
    Error::new(
        codes::KEY_CHANGED,
        "The keys of the user are not the same as before.",
    )
}

fn latest_keys<'t>(user: &'t TrustedUser<'_>) -> Result<&'t UserPublicKeys> {
    user.latest_keys().ok_or_else(not_trusted)
}

/// Signs the public key of a new version, and adds it to the history.
fn seal_group_key(
    pair: &GroupKeyPair,
    previous: Option<&KeyDigest>,
    vault: &Vault,
) -> Result<(NewGroupKey, KeyDigest)> {
    let me = vault.latest_pair()?;
    let public = pair.public_key(me)?;
    let key = NewGroupKey {
        kem_public_key: Bytes(public.kem_public_key().to_vec()),
        signature: Bytes(public.signature().to_vec()),
    };
    let history = KeyDigest::of_group(previous, &public, me.public_keys());
    Ok((key, history))
}

fn seal_group_share(
    pair: &GroupKeyPair,
    member: &UserPublicKeys,
    vault: &Vault,
    history: &KeyDigest,
) -> Result<NewGroupKeyShare> {
    let share = share_group_key(pair, member, vault.latest_pair()?, history)?;
    Ok(NewGroupKeyShare {
        user_id: member.user_id(),
        recipient_key_version: member.version(),
        wrapped_key: Bytes(share.wrapped_key),
        signature: Bytes(share.signature.to_vec()),
    })
}

/// Creates a group whose only member and manager is the user.
pub(crate) fn seal_group(vault: &Vault, name: &str) -> Result<NewGroup> {
    let me = vault.latest_pair()?;
    let id = Uuid::now_v7();
    let pair = GroupKeyPair::generate(id)?;
    let membership = Membership {
        group_id: id,
        group_key_version: 1,
        user_id: vault.user_id(),
        user_keys: me.public_keys().digest(),
        is_manager: true,
    };
    let (key, history) = seal_group_key(&pair, None, vault)?;
    Ok(NewGroup {
        id,
        name: name.trim().to_owned(),
        signed_by_key_version: me.public_keys().version(),
        key,
        membership_signature: Bytes(sign_membership(&membership, me).to_vec()),
        share: seal_group_share(&pair, me.public_keys(), vault, &history)?,
    })
}

impl SyncedData {
    /// Encrypts a change to who can use a directory. Returns nothing if everything is already right.
    ///
    /// Without the wanted access this only does what is needed to keep the present one: a new key after someone has lost
    /// their access elsewhere, and the keys that someone hasn't got yet.
    pub(crate) fn seal_directory_access(
        &self,
        vault: &Vault,
        id: Uuid,
        wanted: Option<&WantedAccess>,
        recipients: Option<&Recipients>,
        seen_revision: Option<u64>,
    ) -> Result<Option<DirectoryAccessChange>> {
        let directory = self.directory(id)?;
        ensure_shared(directory)?;
        let mut opener = Opener::with_recipients(vault, self, recipients);
        self.directory_access(&mut opener, directory, wanted, seen_revision)
    }

    fn directory_access(
        &self,
        opener: &mut Opener<'_>,
        directory: &SealedDirectory,
        wanted: Option<&WantedAccess>,
        seen_revision: Option<u64>,
    ) -> Result<Option<DirectoryAccessChange>> {
        let vault = opener.vault;
        let me = vault.latest_pair()?;
        let trusted = opener.trust.directory(directory).ok_or_else(not_trusted)?;
        let info = trusted.info;
        let version = directory.key_version;
        let current = trusted.versions.last().ok_or_else(not_trusted)?;
        if !trusted.can(vault.user_id(), version, Permission::Manage) {
            return Err(Error::new(
                codes::PERMISSION_NEEDED,
                "Only those who manage the directory can do this.",
            ));
        }

        if wanted.is_none() && !current.unverified.is_empty() {
            return Err(key_changed());
        }

        let mut present = WantedAccess::new();
        let mut group_versions: BTreeMap<Uuid, u32> = BTreeMap::new();
        for (recipient, permission) in &current.grants {
            let recipient = match *recipient {
                RecipientId::User(id) => Recipient::User(id),
                RecipientId::GroupKey(id, version) => {
                    group_versions.insert(id, version);
                    Recipient::Group(id)
                }
                RecipientId::Group(_) => continue,
            };
            let highest = present.entry(recipient).or_insert(*permission);
            *highest = (*highest).max(*permission);
        }

        let mut needs_new_key = info.needs_new_key;
        let kept;
        let wanted = match wanted {
            Some(wanted) => {
                // The user's own copy of the earlier keys is trusted only from the creator of a key
                let own = Recipient::User(vault.user_id());
                needs_new_key |= wanted.contains_key(&own) && !present.contains_key(&own);
                wanted
            }
            None => {
                kept = present
                    .iter()
                    .filter(|(recipient, _)| match recipient {
                        Recipient::User(id) => opener.trust.users.contains_key(id),
                        // Unlike a deleted group, one that can't be trusted stops here below
                        Recipient::Group(id) => opener
                            .trust
                            .group(*id)
                            .is_none_or(|group| !group.info.is_deleted),
                    })
                    .map(|(recipient, permission)| (*recipient, *permission))
                    .collect();
                &kept
            }
        };
        needs_new_key |= present.iter().any(|(recipient, permission)| {
            wanted.get(recipient).is_none_or(|new| new < permission)
        });
        // They may have the key, so leaving them out needs a new one. Keeping them fails below
        needs_new_key |= !current.unverified.is_empty();

        // Everyone's public key, and the versions of the directory key they have
        let mut targets = Vec::with_capacity(wanted.len());
        for (recipient, permission) in wanted {
            match *recipient {
                Recipient::User(id) => {
                    let user = find_user(&opener.trust, id)?;
                    let held: BTreeSet<u32> = info
                        .held_keys
                        .iter()
                        .filter(|key| key.user_id == Some(id))
                        .map(|key| key.key_version)
                        .collect();
                    needs_new_key |= !user.is_active() && held.contains(&version);
                    let keys = latest_keys(user)?;
                    targets.push(Target {
                        recipient: RecipientId::User(id),
                        present: present.get(recipient).copied(),
                        permission: *permission,
                        held,
                        public_keys: keys.digest(),
                        key: user
                            .is_active()
                            .then(|| TargetKey::User(Box::new(keys.clone()))),
                    });
                }
                Recipient::Group(id) => {
                    let group = match opener.trust.groups.get(&id) {
                        Some(Some(group)) if !group.info.is_deleted => group,
                        Some(None) => return Err(not_trusted()),
                        _ => return Err(group_not_found()),
                    };
                    let latest = group.current().ok_or_else(group_not_found)?;
                    let group_version = latest.key.version();
                    needs_new_key |= group_versions
                        .get(&id)
                        .is_some_and(|version| *version != group_version);
                    targets.push(Target {
                        recipient: RecipientId::GroupKey(id, group_version),
                        present: present.get(recipient).copied(),
                        permission: *permission,
                        held: info
                            .held_keys
                            .iter()
                            .filter(|key| {
                                key.group_id == Some(id)
                                    && key.recipient_key_version == group_version
                            })
                            .map(|key| key.key_version)
                            .collect(),
                        public_keys: latest.history,
                        key: Some(TargetKey::Group(Box::new(latest.key.clone()))),
                    });
                }
            }
        }

        let access_revision = seen_revision.unwrap_or(info.access_revision);
        let mut new_key = None;
        let mut all_keys: BTreeMap<u32, DirectoryKey> = BTreeMap::new();
        let mut target_version = version;
        let mut histories: Vec<KeyDigest> = trusted.versions.iter().map(|v| v.history).collect();
        // Opening the latest key proves who created each version of it, and so who can give access to others
        let has_new_shares = targets
            .iter()
            .any(|target| target.key.is_some() && (1..=version).any(|v| !target.held.contains(&v)));
        if has_new_shares {
            opener.key(directory, version)?;
        }
        if needs_new_key {
            let properties = opener.properties(directory)?;
            let key = opener.key(directory, version)?.rotate()?;
            target_version = key.version();
            let revision = directory
                .revision
                .checked_add(1)
                .ok_or(vault_crypto::Error::VersionOverflow)?;
            let sealed = seal_directory_properties(&key, revision, properties.as_bytes(), me)?;
            new_key = Some(NewDirectoryKey {
                revision,
                properties: Bytes(sealed.content),
                signature: Bytes(sealed.signature.to_vec()),
            });
            histories.push(KeyDigest::of_directory(
                histories.last(),
                directory.id,
                target_version,
                me.public_keys(),
            ));
            all_keys.insert(target_version, key);
        }

        let mut permissions = Vec::new();
        let mut keys = Vec::new();
        for target in &targets {
            let (user_id, group_id, group_key_version) = match target.recipient {
                RecipientId::User(id) => (Some(id), None, None),
                RecipientId::Group(id) => (None, Some(id), None),
                RecipientId::GroupKey(id, version) => (None, Some(id), Some(version)),
            };
            if needs_new_key || target.present < Some(target.permission) {
                let grant = PermissionGrant {
                    directory_id: directory.id,
                    directory_key_version: target_version,
                    recipient: target.recipient,
                    recipient_keys: target.public_keys,
                    permission: target.permission,
                };
                permissions.push(NewPermission {
                    user_id,
                    group_id,
                    group_key_version,
                    permission: permission_name(target.permission),
                    signature: Bytes(sign_permission(&grant, me).to_vec()),
                });
            }
            let Some(public) = &target.key else {
                continue;
            };
            let missing = (1..=target_version)
                .zip(&histories)
                .filter(|(key, _)| !target.held.contains(key));
            for (key_version, history) in missing {
                let key = match all_keys.entry(key_version) {
                    Entry::Occupied(key) => key.into_mut(),
                    Entry::Vacant(place) => {
                        place.insert(opener.key(directory, key_version)?.clone())
                    }
                };
                let public = match public {
                    TargetKey::User(keys) => PublicRecipient::User(keys),
                    TargetKey::Group(key) => PublicRecipient::Group(key),
                };
                let share = share_directory_key(key, public, me, Some(history))?;
                keys.push(NewSharedKey {
                    key_version,
                    user_id,
                    group_id,
                    recipient_key_version: match public {
                        PublicRecipient::User(keys) => keys.version(),
                        PublicRecipient::Group(key) => key.version(),
                    },
                    wrapped_key: Bytes(share.wrapped_key),
                    signature: Bytes(share.signature.to_vec()),
                });
            }
        }
        if new_key.is_none() && permissions.is_empty() && keys.is_empty() {
            return Ok(None);
        }
        Ok(Some(DirectoryAccessChange {
            access_revision,
            key_version: target_version,
            signed_by_key_version: me.public_keys().version(),
            new_key,
            permissions,
            keys,
        }))
    }

    /// Encrypts a change to the members of a group. Returns nothing if everything is already right.
    ///
    /// Without the wanted members this only does what is needed to keep the present ones. Those the admin has added stay
    /// waiting, as only a person can tell if they belong to the group.
    pub(crate) fn seal_group_access(
        &self,
        vault: &Vault,
        id: Uuid,
        wanted: Option<&WantedMembers>,
        recipients: Option<&Recipients>,
        seen_revision: Option<u64>,
    ) -> Result<Option<GroupAccessChange>> {
        let mut opener = Opener::with_recipients(vault, self, recipients);
        let me = vault.latest_pair()?;
        let user_id = vault.user_id();
        let trust = &opener.trust;
        let group = match trust.groups.get(&id) {
            Some(Some(group)) if !group.info.is_deleted => group,
            Some(None) => return Err(not_trusted()),
            _ => return Err(group_not_found()),
        };
        let info = group.info;
        let allowed: BTreeSet<Uuid> = info.members.iter().map(|member| member.user_id).collect();
        let (present, held_by, version) = match (group.current(), info.keys.last()) {
            (Some(current), Some(key)) => {
                if current.members.get(&user_id) != Some(&true) {
                    return Err(Error::new(
                        codes::MANAGER_NEEDED,
                        "Only a manager of the group can do this.",
                    ));
                }
                let held_by: BTreeSet<Uuid> = key.held_by.iter().copied().collect();
                (current.members.clone(), held_by, current.key.version())
            }
            // The first key is a decision of a person
            _ if wanted.is_none() => return Ok(None),
            _ => (WantedMembers::new(), BTreeSet::new(), 0),
        };

        let previous = group.current().map(|current| current.history);
        let has_unverified = group
            .current()
            .is_some_and(|current| !current.unverified.is_empty());
        if wanted.is_none() && has_unverified {
            return Err(key_changed());
        }

        // Those the admin has removed are not in the group any more
        let kept: WantedMembers = present
            .iter()
            .filter(|(id, _)| allowed.contains(id) && trust.users.contains_key(id))
            .map(|(id, is_manager)| (*id, *is_manager))
            .collect();
        let wanted = wanted.unwrap_or(&kept);
        let is_active = |id: &Uuid| find_user(trust, *id).map(TrustedUser::is_active);
        let mut needs_new_key = version == 0 || info.needs_new_key || has_unverified;
        for (id, was_manager) in &present {
            let is_kept = wanted
                .get(id)
                .is_some_and(|is_manager| is_manager >= was_manager);
            needs_new_key |=
                !is_kept || !allowed.contains(id) || (held_by.contains(id) && !is_active(id)?);
        }

        // Only those already in the group can be in it with a new key. The others are added after that
        let members: Vec<(Uuid, bool)> = wanted
            .iter()
            .filter(|(id, _)| !needs_new_key || version == 0 || allowed.contains(id))
            .map(|(id, is_manager)| (*id, *is_manager))
            .collect();
        let mut public_keys = Vec::with_capacity(members.len());
        let mut digests = BTreeMap::new();
        for (id, _) in &members {
            let user = find_user(trust, *id)?;
            digests.insert(*id, latest_keys(user)?.digest());
            if user.is_active() && (needs_new_key || !held_by.contains(id)) {
                public_keys.push(latest_keys(user)?.clone());
            }
        }

        let access_revision = seen_revision.unwrap_or(info.access_revision);
        let pair = match (needs_new_key, version) {
            (_, 0) => GroupKeyPair::generate(id)?,
            (true, _) => opener.group_pair(id, version)?.rotate()?,
            (false, _) if public_keys.is_empty() => {
                let is_same = members
                    .iter()
                    .all(|(id, is_manager)| present.get(id) == Some(is_manager));
                if is_same {
                    return Ok(None);
                }
                opener.group_pair(id, version)?.clone()
            }
            _ => opener.group_pair(id, version)?.clone(),
        };
        let (new_key, history) = match previous {
            Some(history) if !needs_new_key => (None, history),
            previous => {
                let (key, history) = seal_group_key(&pair, previous.as_ref(), vault)?;
                (Some(key), history)
            }
        };
        let signed = members
            .iter()
            .filter(|(id, is_manager)| needs_new_key || present.get(id) != Some(is_manager))
            .map(|(member_id, is_manager)| {
                let membership = Membership {
                    group_id: id,
                    group_key_version: pair.version(),
                    user_id: *member_id,
                    user_keys: digests[member_id],
                    is_manager: *is_manager,
                };
                NewMembership {
                    user_id: *member_id,
                    is_manager: *is_manager,
                    signature: Bytes(sign_membership(&membership, me).to_vec()),
                }
            })
            .collect();
        Ok(Some(GroupAccessChange {
            access_revision,
            key_version: pair.version(),
            signed_by_key_version: me.public_keys().version(),
            new_key,
            members: signed,
            keys: public_keys
                .iter()
                .map(|member| seal_group_share(&pair, member, vault, &history))
                .collect::<Result<_>>()?,
        }))
    }

    /// What the user's app should do as a manager. Something that can't be done now is left for later.
    pub(crate) fn upkeep(&self, vault: &Vault) -> Vec<Upkeep> {
        let groups: Vec<_> = self
            .access
            .groups
            .iter()
            .filter(|group| !group.is_deleted)
            .filter_map(|group| {
                let change = self.seal_group_access(vault, group.id, None, None, None);
                Some(Upkeep::Group(group.id, change.ok()??))
            })
            .collect();
        // The directories need the new keys of the groups
        if !groups.is_empty() {
            return groups;
        }
        let mut opener = Opener::new(vault, self);
        self.shared_directories()
            .filter_map(|directory| {
                let change = self.directory_access(&mut opener, directory, None, None);
                Some(Upkeep::Directory(directory.id, change.ok()??))
            })
            .collect()
    }

    /// Encrypts again the entries that still have an earlier key of their directory. One manager's app is enough.
    pub(crate) fn seal_renewals(&self, vault: &Vault) -> Result<Vec<ChangeRequest>> {
        let mut opener = Opener::new(vault, self);
        let managed: BTreeSet<Uuid> = self
            .shared_directories()
            .filter(|directory| {
                opener.trust.directory(directory).is_some_and(|trusted| {
                    trusted.can(vault.user_id(), directory.key_version, Permission::Manage)
                })
            })
            .map(|directory| directory.id)
            .collect();
        self.seal_again(&mut opener, &managed)
    }

    /// Everyone and every group that something can be shared with.
    pub(crate) fn share_targets(&self, vault: &Vault, recipients: &Recipients) -> ShareTargets {
        // Also with what the user already has, as it may show that someone's keys have been replaced
        let trust = Trust::new(vault, &self.pins, &self.access, Some(recipients));
        let users: BTreeSet<_> = recipients.users.iter().map(|u| u.id.to_string()).collect();
        let groups: BTreeSet<_> = recipients.groups.iter().map(|g| g.id.to_string()).collect();
        ShareTargets {
            users: known_users(&trust)
                .into_iter()
                .filter(|user| users.contains(&user.id))
                .collect(),
            groups: opened_groups(&trust)
                .into_iter()
                .filter(|group| groups.contains(&group.id))
                .collect(),
        }
    }

    /// Remembers who was seen in the list, so that the one who is given access is the same.
    pub(crate) fn pin_recipients(&mut self, vault: &Vault, recipients: &Recipients) {
        let mut pins = self.pins.clone();
        Trust::new(vault, &self.pins, &self.access, Some(recipients)).add_to(&mut pins);
        self.pins = pins;
    }
}

struct Target {
    recipient: RecipientId,
    present: Option<Permission>,
    permission: Permission,
    held: BTreeSet<u32>,
    /// What the permission is signed for.
    public_keys: KeyDigest,
    /// Missing if the user is disabled. They get the keys after being enabled again.
    key: Option<TargetKey>,
}

enum TargetKey {
    User(Box<UserPublicKeys>),
    Group(Box<vault_crypto::GroupPublicKey>),
}

/// The users the server has told about, for the app to show.
pub(crate) fn known_users(trust: &Trust<'_>) -> Vec<KnownUser> {
    let mut users: Vec<_> = trust
        .users
        .iter()
        .map(|(id, user)| {
            let info = user.as_ref().and_then(|user| user.info);
            KnownUser {
                id: id.to_string(),
                user_name: info.map(|info| info.user_name.clone()),
                display_name: info.map(|info| info.display_name.clone()),
                is_active: user.as_ref().is_some_and(TrustedUser::is_active),
                fingerprint: user
                    .as_ref()
                    .and_then(|user| Some(user.latest_keys()?.fingerprint())),
            }
        })
        .collect();
    users.sort_by(|a, b| (&a.user_name, &a.id).cmp(&(&b.user_name, &b.id)));
    users
}

pub(crate) fn opened_groups(trust: &Trust<'_>) -> Vec<OpenedGroup> {
    let mut groups: Vec<_> = trust
        .groups
        .values()
        .flatten()
        .map(|group| {
            let current = group.current();
            let approved = current.map(|version| &version.members);
            let mut members: BTreeMap<Uuid, (bool, bool)> = group
                .info
                .members
                .iter()
                .map(|member| (member.user_id, (member.is_manager, true)))
                .collect();
            for (id, is_manager) in approved.into_iter().flatten() {
                members.insert(*id, (*is_manager, false));
            }
            OpenedGroup {
                id: group.info.id.to_string(),
                name: group.info.name.clone(),
                revision: group.info.access_revision,
                is_deleted: group.info.is_deleted,
                is_in_use: current.is_some(),
                created_by: group
                    .versions
                    .first()
                    .map(|version| version.creator.to_string()),
                is_manager: match approved {
                    Some(approved) => approved.get(&trust.user_id) == Some(&true),
                    None => members
                        .get(&trust.user_id)
                        .is_some_and(|(is_manager, _)| *is_manager),
                },
                members: members
                    .into_iter()
                    .map(|(id, (is_manager, is_waiting))| GroupMember {
                        user_id: id.to_string(),
                        is_manager,
                        is_waiting,
                    })
                    .collect(),
            }
        })
        .collect();
    groups.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    groups
}

/// Who can use a directory, or nothing if it can't be trusted.
pub(crate) fn opened_access(
    trust: &Trust<'_>,
    directory: &SealedDirectory,
) -> Option<DirectoryAccessInfo> {
    let trusted = trust.directory(directory)?;
    let current = trusted.versions.last()?;
    let mut grants: BTreeMap<Recipient, Permission> = BTreeMap::new();
    for (recipient, permission) in &current.grants {
        let recipient = match *recipient {
            RecipientId::User(id) => Recipient::User(id),
            RecipientId::Group(id) | RecipientId::GroupKey(id, _) => Recipient::Group(id),
        };
        let highest = grants.entry(recipient).or_insert(*permission);
        *highest = (*highest).max(*permission);
    }
    Some(DirectoryAccessInfo {
        revision: trusted.info.access_revision,
        created_by: trusted.versions.first()?.creator.to_string(),
        permission: trusted
            .permission(trust.user_id, directory.key_version)
            .map(|permission| permission_name(permission).to_owned()),
        grants: grants
            .into_iter()
            .map(|(recipient, permission)| {
                let (user_id, group_id) = match recipient {
                    Recipient::User(id) => (Some(id.to_string()), None),
                    Recipient::Group(id) => (None, Some(id.to_string())),
                };
                AccessGrant {
                    user_id,
                    group_id,
                    permission: permission_name(permission).to_owned(),
                }
            })
            .collect(),
    })
}

/// Fails for a directory that isn't shared, or that the user doesn't have.
fn ensure_shared(directory: &SealedDirectory) -> Result<()> {
    if directory.is_personal {
        return Err(directory_not_found());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
