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

//! Tests sharing with a server that can be made to lie.

use super::*;
use crate::{
    access::{
        AccessState, DirectoryAccess, GroupAccess, GroupKeyInfo, GroupMemberInfo, HeldKey,
        KeyCreator, PublicKeys, PublicUser, SignedMembership, SignedPermission,
    },
    data::{NewDirectory, Opener, SealedEntry, SharedKey, Signer, SyncResult},
    models::{EntryChanges, EntryToSave},
};

struct DirectoryState {
    sealed: SealedDirectory,
    access: DirectoryAccess,
    /// The keys, with the user or the group they are for.
    keys: Vec<(Uuid, SharedKey)>,
}

struct GroupState {
    info: GroupAccess,
    keys: Vec<(Uuid, SharedKey)>,
}

/// Does what the real server does with valid requests, without checking them.
#[derive(Default)]
struct World {
    users: Vec<PublicUser>,
    directories: Vec<DirectoryState>,
    groups: Vec<GroupState>,
    entries: Vec<SealedEntry>,
}

/// A user's app.
struct App {
    vault: Vault,
    data: SyncedData,
}

impl App {
    fn id(&self) -> Uuid {
        self.vault.user_id()
    }

    fn signer(&self) -> Signer {
        Signer {
            user_id: self.id(),
            key_version: 1,
        }
    }

    fn sync(&mut self, world: &World) {
        self.receive(world.answer(self.id())).unwrap();
    }

    fn receive(&mut self, answer: SyncResult) -> Result<()> {
        self.data.apply(answer)?;
        self.data.settle(&self.vault);
        Ok(())
    }

    /// The same user on a device that has seen nothing yet.
    fn on_new_device(&self) -> Self {
        let sealed = self.vault.sealed_keys().unwrap().unwrap();
        let user_key = self.vault.user_key.clone();
        let pair = vault_crypto::UserKeyPair::unwrap(&user_key, 1, &sealed.wrapped_private_keys.0);
        Self {
            vault: Vault {
                user_key,
                key_pairs: vec![pair.unwrap()],
            },
            data: SyncedData::default(),
        }
    }

    fn texts(&mut self) -> Vec<Option<String>> {
        let mut texts: Vec<_> = self
            .data
            .open_all(&self.vault)
            .entries
            .into_iter()
            .map(|entry| entry.content)
            .collect();
        texts.sort();
        texts
    }

    fn permission(&mut self) -> Option<String> {
        let contents = self.data.open_all(&self.vault);
        contents
            .directories
            .first()?
            .access
            .as_ref()?
            .permission
            .clone()
    }

    fn save(&self, world: &mut World, directory_id: Uuid, content: &str) {
        let changes = EntryChanges {
            saved: vec![EntryToSave {
                id: None,
                directory_id: directory_id.to_string(),
                revision: 0,
                content: content.to_owned(),
            }],
            deleted: Vec::new(),
        };
        world.save(self, self.data.seal_changes(&self.vault, &changes).unwrap());
    }

    fn change(
        &self,
        world: &World,
        id: Uuid,
        wanted: &[(Recipient, Permission)],
    ) -> Result<Option<DirectoryAccessChange>> {
        let wanted = wanted.iter().copied().collect();
        self.data.seal_directory_access(
            &self.vault,
            id,
            Some(&wanted),
            Some(&world.recipients()),
            None,
        )
    }

    /// Changes the access, and gets the result.
    fn give(&mut self, world: &mut World, id: Uuid, wanted: &[(Recipient, Permission)]) {
        let change = self.change(world, id, wanted).unwrap().unwrap();
        world.change_directory(self, id, change);
        self.sync(world);
    }

    fn change_group(
        &self,
        world: &World,
        id: Uuid,
        members: &[(Uuid, bool)],
    ) -> Result<Option<GroupAccessChange>> {
        let wanted = members.iter().copied().collect();
        self.data.seal_group_access(
            &self.vault,
            id,
            Some(&wanted),
            Some(&world.recipients()),
            None,
        )
    }

    fn set_members(&mut self, world: &mut World, id: Uuid, members: &[(Uuid, bool)]) {
        let change = self.change_group(world, id, members).unwrap().unwrap();
        world.change_group(self, id, change);
        self.sync(world);
    }

    /// Does what the app does by itself after synchronizing. Returns the number of changes.
    fn keep_up(&mut self, world: &mut World) -> usize {
        let mut count = 0;
        self.sync(world);
        loop {
            let tasks = self.data.upkeep(&self.vault);
            if tasks.is_empty() {
                break;
            }
            for task in tasks {
                count += 1;
                assert!(count < 10, "it never ends");
                match task {
                    Upkeep::Group(id, change) => world.change_group(self, id, change),
                    Upkeep::Directory(id, change) => world.change_directory(self, id, change),
                }
            }
            self.sync(world);
        }
        world.save(self, self.data.seal_renewals(&self.vault).unwrap());
        self.sync(world);
        count
    }
}

impl World {
    fn add_user(&mut self, name: &str) -> App {
        let vault = Vault::create(Uuid::now_v7()).unwrap();
        let keys = vault.latest_pair().unwrap().public_keys();
        self.users.push(PublicUser {
            id: keys.user_id(),
            user_name: name.to_owned(),
            display_name: name.to_owned(),
            is_active: true,
            keys: vec![PublicKeys {
                version: 1,
                kem_public_key: Bytes(keys.kem_public_key().to_vec()),
                signing_public_key: Bytes(keys.signing_public_key().to_vec()),
                signature: Bytes(keys.signature().to_vec()),
            }],
        });
        App {
            vault,
            data: SyncedData::default(),
        }
    }

    fn create(&mut self, app: &mut App, is_shared: bool) -> Uuid {
        let new = SyncedData::seal_directory(&app.vault, "properties", is_shared).unwrap();
        let id = new.id;
        self.directories.push(DirectoryState {
            access: created_access(app, &new),
            keys: vec![(
                app.id(),
                SharedKey {
                    version: 1,
                    recipient_key_version: 1,
                    wrapped_key: new.wrapped_key,
                    signature: new.wrapped_key_signature,
                    signed_by: app.signer(),
                    group_id: None,
                },
            )],
            sealed: SealedDirectory {
                id,
                is_personal: !is_shared,
                change_number: 0,
                revision: 1,
                key_version: 1,
                properties: new.properties,
                signature: new.signature,
                signed_by: app.signer(),
                keys: Vec::new(),
            },
        });
        app.sync(self);
        id
    }

    fn directory(&mut self, id: Uuid) -> &mut DirectoryState {
        self.directories
            .iter_mut()
            .find(|directory| directory.sealed.id == id)
            .unwrap()
    }

    fn group(&mut self, id: Uuid) -> &mut GroupState {
        self.groups
            .iter_mut()
            .find(|group| group.info.id == id)
            .unwrap()
    }

    fn user(&mut self, app: &App) -> &mut PublicUser {
        self.users
            .iter_mut()
            .find(|user| user.id == app.id())
            .unwrap()
    }

    fn change_directory(&mut self, app: &App, id: Uuid, change: DirectoryAccessChange) {
        let state = self.directory(id);
        assert_eq!(change.access_revision, state.access.access_revision);
        state.access.access_revision += 1;
        if let Some(key) = change.new_key {
            assert_eq!(change.key_version, state.sealed.key_version + 1);
            state.sealed.key_version = change.key_version;
            state.sealed.revision = key.revision;
            state.sealed.properties = key.properties;
            state.sealed.signature = key.signature;
            state.sealed.signed_by = app.signer();
            state.access.needs_new_key = false;
            state.access.key_versions.push(KeyCreator {
                key_version: change.key_version,
                created_by: app.signer(),
            });
            let kept: Vec<_> = change
                .permissions
                .iter()
                .map(|new| (new.user_id.or(new.group_id).unwrap(), new.group_key_version))
                .collect();
            state.keys.retain(|(recipient, key)| {
                let group_version = key.group_id.map(|_| key.recipient_key_version);
                kept.contains(&(*recipient, group_version))
            });
        }
        assert_eq!(change.key_version, state.sealed.key_version);
        for new in change.permissions {
            state.access.permissions.retain(|old| {
                old.key_version != change.key_version
                    || (old.user_id, old.group_id) != (new.user_id, new.group_id)
            });
            state.access.permissions.push(SignedPermission {
                key_version: change.key_version,
                user_id: new.user_id,
                group_id: new.group_id,
                group_key_version: new.group_key_version,
                permission: new.permission.to_owned(),
                signature: new.signature,
                signed_by: app.signer(),
            });
        }
        for key in change.keys {
            state.keys.push((
                key.user_id.or(key.group_id).unwrap(),
                SharedKey {
                    version: key.key_version,
                    recipient_key_version: key.recipient_key_version,
                    wrapped_key: key.wrapped_key,
                    signature: key.signature,
                    signed_by: app.signer(),
                    group_id: key.group_id,
                },
            ));
        }
    }

    fn create_group(&mut self, app: &mut App) -> Uuid {
        let new = seal_group(&app.vault, "group").unwrap();
        self.add_group(new.id, &[(app.id(), true)]);
        let change = GroupAccessChange {
            access_revision: 0,
            key_version: 1,
            signed_by_key_version: 1,
            new_key: Some(new.key),
            members: vec![NewMembership {
                user_id: app.id(),
                is_manager: true,
                signature: new.membership_signature,
            }],
            keys: vec![new.share],
        };
        self.change_group(app, new.id, change);
        app.sync(self);
        new.id
    }

    /// Creates a group the way the admin does.
    fn add_group(&mut self, id: Uuid, members: &[(Uuid, bool)]) {
        self.groups.push(GroupState {
            info: GroupAccess {
                id,
                name: "group".to_owned(),
                is_deleted: false,
                key_version: 0,
                access_revision: 0,
                needs_new_key: false,
                keys: Vec::new(),
                memberships: Vec::new(),
                members: members.iter().map(|m| member(m.0, m.1)).collect(),
            },
            keys: Vec::new(),
        });
    }

    fn change_group(&mut self, app: &App, id: Uuid, change: GroupAccessChange) {
        let GroupState { info, keys } = self.group(id);
        assert_eq!(change.access_revision, info.access_revision);
        info.access_revision += 1;
        let has_new_key = change.new_key.is_some();
        if let Some(key) = change.new_key {
            assert_eq!(change.key_version, info.key_version + 1);
            info.key_version = change.key_version;
            info.needs_new_key = false;
            info.keys.push(GroupKeyInfo {
                key_version: change.key_version,
                kem_public_key: key.kem_public_key,
                signature: key.signature,
                created_by: app.signer(),
                held_by: Vec::new(),
                share: None,
            });
            let removed: Vec<_> = info
                .memberships
                .iter()
                .filter(|old| old.key_version + 1 == change.key_version)
                .map(|old| old.user_id)
                .filter(|id| !change.members.iter().any(|new| new.user_id == *id))
                .collect();
            info.members.retain(|m| !removed.contains(&m.user_id));
        }
        assert_eq!(change.key_version, info.key_version);
        for new in change.members {
            let is_known = info.members.iter().any(|m| m.user_id == new.user_id);
            assert!(is_known || !has_new_key || change.key_version == 1);
            info.members.retain(|m| m.user_id != new.user_id);
            info.members.push(member(new.user_id, new.is_manager));
            info.memberships
                .retain(|old| (old.key_version, old.user_id) != (change.key_version, new.user_id));
            info.memberships.push(SignedMembership {
                key_version: change.key_version,
                user_id: new.user_id,
                is_manager: new.is_manager,
                signature: new.signature,
                signed_by: app.signer(),
            });
        }
        for key in change.keys {
            info.keys.last_mut().unwrap().held_by.push(key.user_id);
            keys.push((
                key.user_id,
                SharedKey {
                    version: change.key_version,
                    recipient_key_version: key.recipient_key_version,
                    wrapped_key: key.wrapped_key,
                    signature: key.signature,
                    signed_by: app.signer(),
                    group_id: None,
                },
            ));
        }
        if has_new_key {
            for directory in &mut self.directories {
                let version = directory.sealed.key_version;
                let uses_group = |permission: &SignedPermission| {
                    permission.group_id == Some(id) && permission.key_version == version
                };
                if directory.access.permissions.iter().any(uses_group) {
                    directory.access.needs_new_key = true;
                    directory.access.access_revision += 1;
                }
            }
        }
    }

    fn save(&mut self, app: &App, requests: Vec<ChangeRequest>) {
        for new in requests.into_iter().flat_map(|request| request.saved) {
            assert_eq!(
                new.key_version,
                self.directory(new.directory_id).sealed.key_version
            );
            self.add_entry(SealedEntry {
                id: new.id,
                directory_id: new.directory_id,
                revision: new.revision,
                key_version: new.key_version,
                wrapped_key: Some(new.wrapped_key),
                content: Some(new.content),
                signature: new.signature,
                signed_by: app.signer(),
                created_at: String::new(),
                saved_at: String::new(),
                deleted_at: None,
            });
        }
    }

    fn add_entry(&mut self, entry: SealedEntry) {
        self.directory(entry.directory_id).sealed.change_number += 1;
        self.entries.retain(|known| known.id != entry.id);
        self.entries.push(entry);
    }

    fn info(&self, group: &GroupState, user_id: Uuid) -> GroupAccess {
        let mut info = group.info.clone();
        for key in &mut info.keys {
            key.share = group
                .keys
                .iter()
                .find(|(id, share)| *id == user_id && share.version == key.key_version)
                .map(|(_, share)| share.clone());
        }
        info
    }

    fn recipients(&self) -> Recipients {
        Recipients {
            groups: self
                .groups
                .iter()
                .filter(|group| group.info.key_version > 0 && !group.info.is_deleted)
                .map(|group| group.info.clone())
                .collect(),
            users: self.users.clone(),
        }
    }

    /// What the user gets. The entries are always sent again.
    fn answer(&self, user_id: Uuid) -> SyncResult {
        let is_member = |group: &GroupState| {
            let info = &group.info;
            info.members.iter().any(|m| m.user_id == user_id)
                && info
                    .memberships
                    .iter()
                    .any(|m| m.user_id == user_id && m.key_version == info.key_version)
        };
        let groups: Vec<_> = self
            .groups
            .iter()
            .filter(|group| is_member(group))
            .map(|group| group.info.id)
            .collect();
        let is_visible = |directory: &&DirectoryState| {
            let version = directory.sealed.key_version;
            let is_owner = directory.keys[0].0 == user_id;
            (directory.sealed.is_personal && is_owner)
                || directory.access.permissions.iter().any(|permission| {
                    permission.key_version == version
                        && (permission.user_id == Some(user_id)
                            || permission.group_id.is_some_and(|id| groups.contains(&id)))
                })
        };
        // Only the keys for a version of the group's key that the user has
        let gets_key = |id: &Uuid, key: &SharedKey| {
            *id == user_id
                || self
                    .groups
                    .iter()
                    .filter(|group| group.info.id == *id && groups.contains(id))
                    .flat_map(|group| &group.keys)
                    .any(|(user, share)| {
                        *user == user_id && share.version == key.recipient_key_version
                    })
        };
        self.answer_with(user_id, is_visible, gets_key)
    }

    fn answer_with(
        &self,
        user_id: Uuid,
        is_visible: impl Fn(&&DirectoryState) -> bool,
        gets_key: impl Fn(&Uuid, &SharedKey) -> bool,
    ) -> SyncResult {
        let visible: Vec<_> = self.directories.iter().filter(is_visible).collect();
        SyncResult {
            directories: visible
                .iter()
                .map(|directory| SealedDirectory {
                    keys: directory
                        .keys
                        .iter()
                        .filter(|(recipient, key)| gets_key(recipient, key))
                        .map(|(_, key)| key.clone())
                        .collect(),
                    ..directory.sealed.clone()
                })
                .collect(),
            entries: self
                .entries
                .iter()
                .filter(|entry| visible.iter().any(|d| d.sealed.id == entry.directory_id))
                .cloned()
                .collect(),
            has_more: false,
            access_tag: String::new(),
            access: Some(AccessState {
                directories: visible
                    .iter()
                    .filter(|directory| !directory.sealed.is_personal)
                    .map(|directory| DirectoryAccess {
                        held_keys: directory
                            .keys
                            .iter()
                            .map(|(id, key)| HeldKey {
                                key_version: key.version,
                                user_id: key.group_id.is_none().then_some(*id),
                                group_id: key.group_id,
                                recipient_key_version: key.recipient_key_version,
                            })
                            .collect(),
                        ..directory.access.clone()
                    })
                    .collect(),
                groups: self
                    .groups
                    .iter()
                    .map(|group| self.info(group, user_id))
                    .collect(),
                users: self.users.clone(),
            }),
        }
    }
}

impl GroupState {
    /// The history of the first version, if the given user created it.
    fn history(&self, creator: &App) -> KeyDigest {
        let creator = creator.vault.latest_pair().unwrap().public_keys();
        let key = &self.info.keys[0];
        let (id, public) = (self.info.id, &key.kem_public_key.0);
        let public =
            vault_crypto::GroupPublicKey::verify(id, 1, public, creator, &key.signature.0).unwrap();
        KeyDigest::of_group(None, &public, creator)
    }
}

fn digest(app: &App) -> KeyDigest {
    app.vault.latest_pair().unwrap().public_keys().digest()
}

fn member(user_id: Uuid, is_manager: bool) -> GroupMemberInfo {
    GroupMemberInfo {
        user_id,
        is_manager,
    }
}

fn created_access(app: &App, new: &NewDirectory) -> DirectoryAccess {
    let own = new
        .permission_signature
        .clone()
        .map(|signature| SignedPermission {
            key_version: 1,
            user_id: Some(app.id()),
            group_id: None,
            group_key_version: None,
            permission: "manage".to_owned(),
            signature,
            signed_by: app.signer(),
        });
    DirectoryAccess {
        id: new.id,
        access_revision: 0,
        needs_new_key: false,
        key_versions: vec![KeyCreator {
            key_version: 1,
            created_by: app.signer(),
        }],
        permissions: own.into_iter().collect(),
        held_keys: Vec::new(),
    }
}

fn user(app: &App) -> Recipient {
    Recipient::User(app.id())
}

fn some(texts: &[&str]) -> Vec<Option<String>> {
    texts.iter().map(|text| Some((*text).to_owned())).collect()
}

#[track_caller]
fn assert_code<T>(result: Result<T>, code: &str) {
    match result {
        Ok(_) => panic!("expected {code}"),
        Err(error) => assert_eq!(error.code, code, "{error}"),
    }
}

/// A directory of Alice, where Bob can write, with one entry from both.
fn setup() -> (World, App, App, Uuid) {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mut bob = world.add_user("bob");
    let id = world.create(&mut alice, true);
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Write),
    ];
    alice.give(&mut world, id, &access);
    bob.sync(&world);
    alice.save(&mut world, id, "from alice");
    bob.save(&mut world, id, "from bob");
    alice.sync(&world);
    bob.sync(&world);
    (world, alice, bob, id)
}

const BOTH: [&str; 2] = ["from alice", "from bob"];

#[test]
fn shared_entries_open_for_everyone_with_access() {
    let (mut world, mut alice, mut bob, id) = setup();
    assert_eq!(alice.texts(), some(&BOTH));
    assert_eq!(bob.texts(), some(&BOTH));
    assert_eq!(alice.permission().as_deref(), Some("manage"));
    assert_eq!(bob.permission().as_deref(), Some("write"));

    // Nothing to change, and nothing to do
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Write),
    ];
    assert!(alice.change(&world, id, &access).unwrap().is_none());
    assert_eq!(alice.keep_up(&mut world), 0);
    // Only a manager can give access
    assert_code(bob.change(&world, id, &access), codes::PERMISSION_NEEDED);

    // A manager who isn't the creator can, and doesn't need a new key
    let mut carol = world.add_user("carol");
    alice.give(
        &mut world,
        id,
        &[access[0], (user(&bob), Permission::Manage)],
    );
    bob.sync(&world);
    let more = [
        access[0],
        (user(&bob), Permission::Manage),
        (user(&carol), Permission::Read),
    ];
    bob.give(&mut world, id, &more);
    carol.sync(&world);
    assert_eq!(world.directory(id).sealed.key_version, 1);
    assert_eq!(carol.texts(), some(&BOTH));
    assert_eq!(carol.permission().as_deref(), Some("read"));

    // After Bob is removed, what he saved and gave still counts
    alice.sync(&world);
    alice.give(
        &mut world,
        id,
        &[access[0], (user(&carol), Permission::Read)],
    );
    alice.keep_up(&mut world);
    carol.sync(&world);
    assert_eq!(world.directory(id).sealed.key_version, 2);
    assert_eq!(carol.texts(), some(&BOTH));
}

#[test]
fn removed_user_opens_nothing_saved_after_that() {
    let (mut world, mut alice, bob, id) = setup();
    let old = world.entries.clone();
    alice.give(&mut world, id, &[(user(&alice), Permission::Manage)]);
    alice.save(&mut world, id, "after");
    assert_eq!(alice.keep_up(&mut world), 0);
    assert!(world.entries.iter().all(|entry| entry.key_version == 2));
    assert_eq!(alice.texts(), some(&["after", "from alice", "from bob"]));

    // Even if the server gave Bob everything it has, on this device or a new one
    for mut bob in [bob.on_new_device(), bob] {
        let everything = world.answer_with(bob.id(), |_| true, |_, _| true);
        assert!(everything.directories[0].keys.len() > 1);
        bob.data.apply(everything).unwrap();
        assert_eq!(bob.texts(), [None, None, None]);
        assert!(bob
            .data
            .open_all(&bob.vault)
            .directories
            .iter()
            .all(|directory| directory.properties.is_none()));
    }
    // The old version is what he had already seen
    assert!(old.iter().all(|entry| entry.key_version == 1));
}

#[test]
fn group_members_get_access_through_the_group() {
    let (mut world, mut alice, mut bob, id) = setup();
    let mut carol = world.add_user("carol");
    let group_id = world.create_group(&mut alice);
    alice.set_members(
        &mut world,
        group_id,
        &[(alice.id(), true), (carol.id(), false)],
    );
    let access = [
        (user(&alice), Permission::Manage),
        (Recipient::Group(group_id), Permission::Write),
    ];
    alice.give(&mut world, id, &access);
    alice.keep_up(&mut world);
    carol.sync(&world);
    assert_eq!(carol.permission().as_deref(), Some("write"));
    carol.save(&mut world, id, "from carol");
    alice.sync(&world);
    let all = some(&["from alice", "from bob", "from carol"]);
    assert_eq!(alice.texts(), all);
    assert_eq!(carol.texts(), some(&BOTH));

    // Carol is replaced with Bob, which takes two steps. The directory follows by itself
    let members = [(alice.id(), true), (bob.id(), false)];
    alice.set_members(&mut world, group_id, &members);
    alice.set_members(&mut world, group_id, &members);
    assert!(alice
        .change_group(&world, group_id, &members)
        .unwrap()
        .is_none());
    bob.sync(&world);
    assert_eq!(bob.texts(), [None, None, None]);
    assert!(bob.data.open_all(&bob.vault).directories[0].is_waiting_for_key);
    assert_eq!(alice.keep_up(&mut world), 1);
    bob.sync(&world);
    assert_eq!(bob.texts(), all);
    assert_eq!(alice.texts(), all);

    alice.save(&mut world, id, "after");
    let everything = world.answer_with(carol.id(), |_| true, |_, _| true);
    carol.data.apply(everything).unwrap();
    assert_eq!(carol.texts(), [None, None, None, None]);
}

#[test]
fn member_added_by_the_admin_gets_nothing_without_approval() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mut bob = world.add_user("bob");
    let mut mallory = world.add_user("mallory");
    let group_id = Uuid::now_v7();
    world.add_group(group_id, &[(alice.id(), true), (bob.id(), false)]);
    // The first key is not made by itself
    assert_eq!(alice.keep_up(&mut world), 0);
    alice.set_members(
        &mut world,
        group_id,
        &[(alice.id(), true), (bob.id(), false)],
    );
    let id = world.create(&mut alice, true);
    let access = [
        (user(&alice), Permission::Manage),
        (Recipient::Group(group_id), Permission::Write),
    ];
    alice.give(&mut world, id, &access);
    alice.save(&mut world, id, "secret");

    let info = &mut world.group(group_id).info;
    info.members.push(member(mallory.id(), true));
    info.access_revision += 1;
    assert_eq!(alice.keep_up(&mut world), 0);
    let opened = alice.data.open_all(&alice.vault);
    let waiting: Vec<_> = opened.groups[0]
        .members
        .iter()
        .filter(|member| member.is_waiting)
        .map(|member| member.user_id.clone())
        .collect();
    assert_eq!(waiting, [mallory.id().to_string()]);

    // Also not when the key changes, here because the admin removes Bob
    let info = &mut world.group(group_id).info;
    info.members.retain(|m| m.user_id != bob.id());
    info.needs_new_key = true;
    info.access_revision += 1;
    assert_eq!(alice.keep_up(&mut world), 2);
    alice.save(&mut world, id, "after");
    alice.sync(&world);
    assert_eq!(alice.texts(), some(&["after", "secret"]));
    for app in [&mut mallory, &mut bob] {
        let everything = world.answer_with(app.id(), |_| true, |_, _| true);
        app.data.apply(everything).unwrap();
        assert_eq!(app.texts(), [None, None]);
    }

    let members = [(alice.id(), true), (mallory.id(), false)];
    alice.set_members(&mut world, group_id, &members);
    let mut mallory = mallory.on_new_device();
    mallory.sync(&world);
    assert_eq!(mallory.texts(), some(&["after", "secret"]));
}

#[test]
fn disabled_user_gets_the_new_key_only_after_being_enabled() {
    let (mut world, mut alice, bob, id) = setup();
    world.user(&bob).is_active = false;
    world.directory(id).access.needs_new_key = true;
    assert_eq!(alice.keep_up(&mut world), 1);
    alice.save(&mut world, id, "after");
    let state = world.directory(id);
    assert_eq!(state.sealed.key_version, 2);
    assert!(!state
        .keys
        .iter()
        .any(|(id, key)| *id == bob.id() && key.version == 2));
    assert_eq!(alice.keep_up(&mut world), 0);

    // This is noticed also if the server doesn't ask for it
    world.user(&bob).is_active = true;
    assert_eq!(alice.keep_up(&mut world), 1);
    let mut bob = bob.on_new_device();
    bob.sync(&world);
    assert_eq!(bob.texts(), some(&["after", "from alice", "from bob"]));
    world.user(&bob).is_active = false;
    assert_eq!(alice.keep_up(&mut world), 1);
    assert_eq!(world.directory(id).sealed.key_version, 3);
}

#[test]
fn access_made_up_by_the_server_is_not_accepted() {
    let (mut world, alice, bob, id) = setup();
    let mallory = world.add_user("mallory");
    let group_id = world.create_group(&mut mallory.on_new_device());
    // Mallory makes a permission and a membership, and saves an entry
    let sign = |key_version, recipient, permission| {
        let recipient_keys = match recipient {
            RecipientId::User(_) => digest(&mallory),
            _ => world.groups[0].history(&mallory),
        };
        let grant = PermissionGrant {
            directory_id: id,
            directory_key_version: key_version,
            recipient,
            recipient_keys,
            permission,
        };
        Bytes(sign_permission(&grant, mallory.vault.latest_pair().unwrap()).to_vec())
    };
    let own = |signed_by: Signer| SignedPermission {
        key_version: 1,
        user_id: Some(mallory.id()),
        group_id: None,
        group_key_version: None,
        permission: "manage".to_owned(),
        signature: sign(1, RecipientId::User(mallory.id()), Permission::Manage),
        signed_by,
    };
    let opened = |change: &dyn Fn(&mut SyncResult)| {
        let mut answer = world.answer(alice.id());
        change(&mut answer);
        let mut alice = alice.on_new_device();
        alice.receive(answer).unwrap();
        let contents = alice.data.open_all(&alice.vault);
        let access = contents.directories[0].access.clone();
        let grants = access.map(|access| access.grants.len());
        let task_count = alice.data.upkeep(&alice.vault).len();
        (alice.texts(), grants, task_count)
    };
    let unchanged = (some(&BOTH), Some(2), 0);
    assert_eq!(opened(&|_| {}), unchanged);

    // A permission signed by its own receiver, or claimed to be signed by Alice
    for signer in [mallory.signer(), alice.signer()] {
        let result = opened(&|answer| {
            let directory = &mut answer.access.as_mut().unwrap().directories[0];
            directory.permissions.push(own(signer.clone()));
        });
        assert_eq!(result, unchanged);
    }
    // Bob's permission raised, or given to someone else
    let result = opened(&|answer| {
        let directory = &mut answer.access.as_mut().unwrap().directories[0];
        let permission = directory
            .permissions
            .iter_mut()
            .find(|permission| permission.user_id == Some(bob.id()));
        permission.unwrap().permission = "manage".to_owned();
    });
    assert_eq!(result, (vec![None, some(&BOTH)[0].clone()], Some(1), 0));
    // Mallory's group instead of Bob
    let result = opened(&|answer| {
        let directory = &mut answer.access.as_mut().unwrap().directories[0];
        directory.permissions.push(SignedPermission {
            user_id: None,
            group_id: Some(group_id),
            group_key_version: Some(1),
            signature: sign(1, RecipientId::GroupKey(group_id, 1), Permission::Manage),
            ..own(mallory.signer())
        });
    });
    assert_eq!(result, unchanged);

    // Mallory as the creator, now or after the latest version. A new device can't open anything either
    let result = opened(&|answer| {
        let directory = &mut answer.access.as_mut().unwrap().directories[0];
        directory.key_versions[0].created_by = mallory.signer();
        directory.permissions.push(own(mallory.signer()));
    });
    assert_eq!(result.0, [None, None]);
    assert_eq!(result.2, 0);
    let result = opened(&|answer| {
        answer.directories[0].key_version = 2;
        let directory = &mut answer.access.as_mut().unwrap().directories[0];
        directory.key_versions.push(KeyCreator {
            key_version: 2,
            created_by: mallory.signer(),
        });
    });
    assert_eq!(result, (vec![None, None], None, 0));
}

#[test]
fn own_directory_shown_as_shared_by_someone_else_is_not_given_away() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mallory = world.add_user("mallory");
    let id = world.create(&mut alice, false);
    alice.save(&mut world, id, "secret");
    alice.sync(&world);
    assert_eq!(alice.texts(), some(&["secret"]));

    // Mallory signs everything needed to look like the creator, who has given Alice the permission to manage
    let mut answer = world.answer(alice.id());
    answer.directories[0].is_personal = false;
    let signed = |app: &App| {
        let user_id = app.id();
        let grant = PermissionGrant {
            directory_id: id,
            directory_key_version: 1,
            recipient: RecipientId::User(user_id),
            recipient_keys: digest(app),
            permission: Permission::Manage,
        };
        SignedPermission {
            key_version: 1,
            user_id: Some(user_id),
            group_id: None,
            group_key_version: None,
            permission: "manage".to_owned(),
            signature: Bytes(
                sign_permission(&grant, mallory.vault.latest_pair().unwrap()).to_vec(),
            ),
            signed_by: mallory.signer(),
        }
    };
    answer
        .access
        .as_mut()
        .unwrap()
        .directories
        .push(DirectoryAccess {
            id,
            access_revision: 0,
            needs_new_key: true,
            key_versions: vec![KeyCreator {
                key_version: 1,
                created_by: mallory.signer(),
            }],
            permissions: vec![signed(&mallory), signed(&alice)],
            held_keys: Vec::new(),
        });
    let mut alice = alice.on_new_device();
    alice.receive(answer).unwrap();
    // The permissions are valid as such, but the key isn't accepted
    assert_eq!(alice.permission().as_deref(), Some("manage"));
    assert_eq!(alice.texts(), [None]);
    assert!(alice.data.upkeep(&alice.vault).is_empty());
    assert!(alice.data.seal_renewals(&alice.vault).unwrap().is_empty());
    assert!(alice
        .change(&world, id, &[(user(&alice), Permission::Manage)])
        .is_err());
}

#[test]
fn changed_keys_of_a_user_are_noticed() {
    let (mut world, mut alice, bob, id) = setup();
    let carol = world.add_user("carol");
    let recipients = world.recipients();
    let targets = alice.data.share_targets(&alice.vault, &recipients);
    let fingerprint = carol.vault.fingerprint();
    assert!(targets
        .users
        .iter()
        .any(|user| user.fingerprint == fingerprint));
    alice.data.pin_recipients(&alice.vault, &recipients);

    // Valid keys, but not Carol's
    let mut other = World::default();
    let fake = Vault::create(carol.id()).unwrap();
    let keys = fake.latest_pair().unwrap().public_keys();
    other.users.push(PublicUser {
        keys: vec![PublicKeys {
            version: 1,
            kem_public_key: Bytes(keys.kem_public_key().to_vec()),
            signing_public_key: Bytes(keys.signing_public_key().to_vec()),
            signature: Bytes(keys.signature().to_vec()),
        }],
        ..world.user(&carol).clone()
    });
    *world.user(&carol) = other.users.remove(0);
    let targets = alice.data.share_targets(&alice.vault, &world.recipients());
    let shown = targets
        .users
        .iter()
        .find(|user| user.id == carol.id().to_string())
        .unwrap();
    assert!(shown.fingerprint.is_none() && !shown.is_active);
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Write),
        (user(&carol), Permission::Read),
    ];
    assert_code(alice.change(&world, id, &access), codes::KEY_CHANGED);

    // Added keys are no better, and those of the user's own are never taken from the server
    let extra = world.user(&carol).keys[0].clone();
    world.user(&bob).keys.push(PublicKeys {
        version: 2,
        ..extra.clone()
    });
    world.user(&alice).keys = vec![extra];
    world.directory(id).access.needs_new_key = true;
    alice.sync(&world);
    assert_eq!(alice.texts(), [None, Some("from alice".to_owned())]);
    // Nothing is given to anyone before this is solved
    assert!(alice.data.upkeep(&alice.vault).is_empty());
}

#[test]
fn earlier_access_can_not_be_brought_back() {
    let (mut world, mut alice, mut bob, id) = setup();
    let before = world.answer(alice.id());
    // Something Bob saves with the old key after being removed, with the help of the server
    let changes = |app: &App, content: &str| {
        let changes = EntryChanges {
            saved: vec![EntryToSave {
                id: None,
                directory_id: id.to_string(),
                revision: 0,
                content: content.to_owned(),
            }],
            deleted: Vec::new(),
        };
        app.data.seal_changes(&app.vault, &changes).unwrap()
    };
    let late = changes(&bob, "late").remove(0).saved.remove(0);
    alice.give(&mut world, id, &[(user(&alice), Permission::Manage)]);
    alice.keep_up(&mut world);

    assert_code(alice.receive(before), codes::OLDER_DATA);
    let mut answer = world.answer(alice.id());
    let access = &mut answer.access.as_mut().unwrap().directories[0];
    access.key_versions.pop();
    assert_code(alice.receive(answer), codes::OLDER_DATA);
    let entry = SealedEntry {
        id: late.id,
        directory_id: id,
        revision: 1,
        key_version: 1,
        wrapped_key: Some(late.wrapped_key),
        content: Some(late.content),
        signature: late.signature,
        signed_by: bob.signer(),
        created_at: String::new(),
        saved_at: String::new(),
        deleted_at: None,
    };
    let mut answer = world.answer(alice.id());
    answer.entries.push(entry);
    assert_code(alice.receive(answer), codes::OLDER_DATA);
    assert_eq!(alice.texts(), some(&BOTH));

    // Another history, where Bob made the second key
    let mut answer = world.answer(alice.id());
    let access = &mut answer.access.as_mut().unwrap().directories[0];
    access.key_versions[1].created_by = bob.signer();
    alice.receive(answer).unwrap();
    assert_eq!(alice.texts(), [None, None]);
    alice.sync(&world);
    assert_eq!(alice.texts(), some(&BOTH));

    // A shared directory shown as a personal one
    let mut answer = world.answer(alice.id());
    answer.directories[0].is_personal = true;
    alice.receive(answer).unwrap();
    assert_eq!(alice.texts(), [None, None]);

    // After getting the access back, everything opens again
    alice.sync(&world);
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Read),
    ];
    bob.sync(&world);
    assert!(bob.texts().is_empty());
    alice.give(&mut world, id, &access);
    bob.sync(&world);
    assert_eq!(bob.texts(), some(&BOTH));
    // Something saved by someone who can only read isn't accepted
    let own = changes(&bob, "not allowed");
    world.save(&bob, own);
    alice.sync(&world);
    assert_eq!(alice.texts()[0], None);
    assert_eq!(alice.texts()[1..], some(&BOTH));
}

#[test]
fn membership_signed_by_an_outsider_is_not_accepted() {
    let (mut world, mut alice, bob, id) = setup();
    let mallory = world.add_user("mallory");
    let group_id = world.create_group(&mut alice);
    let members = [(alice.id(), true), (bob.id(), false)];
    alice.set_members(&mut world, group_id, &members);
    let access = [
        (user(&alice), Permission::Manage),
        (Recipient::Group(group_id), Permission::Write),
    ];
    alice.give(&mut world, id, &access);

    // Signed by Mallory, or by a member who isn't a manager
    for signer in [&mallory, &bob] {
        let membership = Membership {
            group_id,
            group_key_version: 1,
            user_id: mallory.id(),
            user_keys: digest(&mallory),
            is_manager: true,
        };
        let pair = signer.vault.latest_pair().unwrap();
        let info = &mut world.group(group_id).info;
        info.members.push(member(mallory.id(), true));
        info.memberships.push(SignedMembership {
            key_version: 1,
            user_id: mallory.id(),
            is_manager: true,
            signature: Bytes(sign_membership(&membership, pair).to_vec()),
            signed_by: signer.signer(),
        });
        let mut alice = alice.on_new_device();
        alice.sync(&world);
        let groups = alice.data.open_all(&alice.vault).groups;
        let shown = groups[0]
            .members
            .iter()
            .find(|member| member.user_id == mallory.id().to_string());
        assert!(shown.unwrap().is_waiting);
        assert!(alice.data.upkeep(&alice.vault).is_empty());
        let info = &mut world.group(group_id).info;
        info.members.pop();
        info.memberships.pop();
    }
}

#[test]
fn removed_manager_can_not_replace_what_happened_after_that() {
    let (mut world, mut alice, mut bob, id) = setup();
    let both = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Manage),
    ];
    alice.give(&mut world, id, &both);
    bob.sync(&world);
    // Bob makes the second key, but the server keeps it from Alice, who then removes Bob
    let mut other = World {
        users: world.users.clone(),
        ..World::default()
    };
    let state = world.directory(id);
    other.directories.push(DirectoryState {
        sealed: state.sealed.clone(),
        access: DirectoryAccess {
            needs_new_key: true,
            ..state.access.clone()
        },
        keys: state.keys.clone(),
    });
    bob.keep_up(&mut other);
    assert_eq!(other.directory(id).sealed.key_version, 2);
    alice.give(&mut world, id, &both[..1]);
    alice.save(&mut world, id, "after");
    alice.keep_up(&mut world);

    // The other history is valid as such, so only what Alice's device has seen tells it apart
    let state = other.directory(id);
    state.access.access_revision = 100;
    state.sealed.change_number = 100;
    let mut answer = other.answer(alice.id());
    answer.entries = Vec::new();
    alice.receive(answer).unwrap();
    let contents = alice.data.open_all(&alice.vault);
    assert!(contents.directories[0].properties.is_none());
    assert!(contents.directories[0].access.is_none());
    let changes = EntryChanges {
        saved: vec![EntryToSave {
            id: None,
            directory_id: id.to_string(),
            revision: 0,
            content: "secret".to_owned(),
        }],
        deleted: Vec::new(),
    };
    assert!(alice.data.seal_changes(&alice.vault, &changes).is_err());
}

/// Replaces the public keys of a user with those of the server. Returns the right ones.
fn replace_keys(world: &mut World, victim: &App) -> Vec<PublicKeys> {
    let fake = Vault::create(victim.id()).unwrap();
    let keys = fake.latest_pair().unwrap().public_keys();
    let keys = vec![PublicKeys {
        version: 1,
        kem_public_key: Bytes(keys.kem_public_key().to_vec()),
        signing_public_key: Bytes(keys.signing_public_key().to_vec()),
        signature: Bytes(keys.signature().to_vec()),
    }];
    std::mem::replace(&mut world.user(victim).keys, keys)
}

#[test]
fn replaced_keys_of_a_user_get_no_directory_key() {
    let (mut world, alice, mut bob, id) = setup();
    let right = replace_keys(&mut world, &bob);
    // It looks like Bob hasn't got the key yet
    world.directory(id).keys.retain(|(who, _)| *who != bob.id());

    let mut alice = alice.on_new_device();
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Write),
    ];
    for needs_new_key in [false, true] {
        world.directory(id).access.needs_new_key = needs_new_key;
        assert_eq!(alice.keep_up(&mut world), 0);
        // Asking for it doesn't help, and the user sees that something is wrong
        assert_code(alice.change(&world, id, &access), codes::KEY_CHANGED);
        let recipients = world.recipients();
        let targets = alice.data.share_targets(&alice.vault, &recipients);
        let shown = targets
            .users
            .iter()
            .find(|user| user.id == bob.id().to_string());
        assert!(shown.unwrap().fingerprint.is_none());
        alice.data.pin_recipients(&alice.vault, &recipients);
    }

    // The wrong keys weren't remembered, so everything works again with the right ones
    world.user(&bob).keys = right;
    world.directory(id).access.needs_new_key = false;
    assert_eq!(alice.keep_up(&mut world), 1);
    bob.sync(&world);
    assert_eq!(bob.texts(), some(&BOTH));

    // Removing them is possible, and makes a new key
    replace_keys(&mut world, &bob);
    let mut alice = alice.on_new_device();
    alice.sync(&world);
    alice.give(&mut world, id, &access[..1]);
    assert_eq!(world.directory(id).sealed.key_version, 2);
    let state = world.directory(id);
    assert!(state.keys.iter().all(|(who, _)| *who == alice.id()));
}

#[test]
fn replaced_keys_of_a_member_get_no_group_key() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let bob = world.add_user("bob");
    let group_id = world.create_group(&mut alice);
    let members = [(alice.id(), true), (bob.id(), false)];
    alice.set_members(&mut world, group_id, &members);

    let right = replace_keys(&mut world, &bob);
    let state = world.group(group_id);
    state.keys.retain(|(who, _)| *who != bob.id());
    state.info.keys[0].held_by.retain(|who| *who != bob.id());
    let mut alice = alice.on_new_device();
    for needs_new_key in [false, true] {
        world.group(group_id).info.needs_new_key = needs_new_key;
        assert_eq!(alice.keep_up(&mut world), 0);
        assert_code(
            alice.change_group(&world, group_id, &members),
            codes::KEY_CHANGED,
        );
    }
    world.user(&bob).keys = right;
    world.group(group_id).info.needs_new_key = false;
    assert_eq!(alice.keep_up(&mut world), 1);
}

#[test]
fn replaced_group_gets_no_directory_key() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mut mallory = world.add_user("mallory");
    let group_id = world.create_group(&mut alice);
    let id = world.create(&mut alice, true);
    let access = [
        (user(&alice), Permission::Manage),
        (Recipient::Group(group_id), Permission::Read),
    ];
    alice.give(&mut world, id, &access);

    // Another group with the same ID, made by Mallory
    let mut other = World {
        users: world.users.clone(),
        ..World::default()
    };
    let other_id = other.create_group(&mut mallory);
    let pair = GroupKeyPair::generate(group_id).unwrap();
    let mallory_pair = mallory.vault.latest_pair().unwrap();
    let public = pair.public_key(mallory_pair).unwrap();
    let mut info = other.group(other_id).info.clone();
    info.id = group_id;
    info.memberships.clear();
    info.access_revision = 100;
    info.keys[0].kem_public_key = Bytes(public.kem_public_key().to_vec());
    info.keys[0].signature = Bytes(public.signature().to_vec());
    world.group(group_id).info = info;
    world.directory(id).keys.retain(|(who, _)| *who != group_id);

    let mut alice = alice.on_new_device();
    assert_eq!(alice.keep_up(&mut world), 0);
    assert_code(alice.change(&world, id, &access), codes::ACCESS_NOT_TRUSTED);
}

#[test]
fn someone_shown_as_the_creator_of_a_directory_gets_no_key() {
    let (mut world, mut alice, mut bob, id) = setup();
    let mallory = world.add_user("mallory");
    let both = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Manage),
    ];
    alice.give(&mut world, id, &both);
    bob.sync(&world);

    // Bob got his key from Alice, but the server says that Mallory created the directory and let them in
    let access = &mut world.directory(id).access;
    access.key_versions[0].created_by = mallory.signer();
    access.permissions = [&mallory, &alice, &bob]
        .into_iter()
        .map(|app| {
            let grant = PermissionGrant {
                directory_id: id,
                directory_key_version: 1,
                recipient: RecipientId::User(app.id()),
                recipient_keys: digest(app),
                permission: Permission::Manage,
            };
            let signature = sign_permission(&grant, mallory.vault.latest_pair().unwrap());
            SignedPermission {
                key_version: 1,
                user_id: Some(app.id()),
                group_id: None,
                group_key_version: None,
                permission: "manage".to_owned(),
                signature: Bytes(signature.to_vec()),
                signed_by: mallory.signer(),
            }
        })
        .collect();
    let mut bob = bob.on_new_device();
    assert_eq!(bob.keep_up(&mut world), 0);
    assert_eq!(bob.texts(), [None, None]);
}

#[test]
fn removed_manager_shown_as_the_creator_of_the_next_key_does_not_get_it() {
    let (mut world, mut alice, bob, id) = setup();
    let mut carol = world.add_user("carol");
    let everyone = [
        (user(&alice), Permission::Manage),
        (user(&carol), Permission::Manage),
        (user(&bob), Permission::Manage),
    ];
    alice.give(&mut world, id, &everyone);
    carol.sync(&world);
    carol.give(&mut world, id, &everyone[..2]);
    carol.keep_up(&mut world);

    // Carol removed Bob, but the server says that Bob made the second key
    let access = &mut world.directory(id).access;
    access.key_versions[1].created_by = bob.signer();
    access.permissions.retain(|old| old.key_version == 1);
    for app in [&alice, &carol, &bob] {
        let grant = PermissionGrant {
            directory_id: id,
            directory_key_version: 2,
            recipient: RecipientId::User(app.id()),
            recipient_keys: digest(app),
            permission: Permission::Manage,
        };
        let signature = sign_permission(&grant, bob.vault.latest_pair().unwrap());
        access.permissions.push(SignedPermission {
            key_version: 2,
            user_id: Some(app.id()),
            group_id: None,
            group_key_version: None,
            permission: "manage".to_owned(),
            signature: Bytes(signature.to_vec()),
            signed_by: bob.signer(),
        });
    }
    // Also not the first key, if only that seems to be missing
    let state = world.directory(id);
    let second = state.keys.iter().find(|(_, key)| key.version == 2);
    let second = second.unwrap().1.clone();
    state
        .keys
        .retain(|(who, key)| *who == alice.id() || key.version == 2);
    state.keys.push((carol.id(), second.clone()));
    state.keys.push((bob.id(), second));
    let mut alice = alice.on_new_device();
    assert_eq!(alice.keep_up(&mut world), 0);
}

#[test]
fn someone_shown_as_the_creator_of_a_group_gets_no_key() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mut bob = world.add_user("bob");
    let mallory = world.add_user("mallory");
    let group_id = world.create_group(&mut alice);
    alice.set_members(
        &mut world,
        group_id,
        &[(alice.id(), true), (bob.id(), true)],
    );
    bob.sync(&world);

    // The same key, but signed by Mallory
    let mallory_pair = mallory.vault.latest_pair().unwrap();
    let public = Opener::new(&bob.vault, &bob.data)
        .group_pair(group_id, 1)
        .unwrap()
        .public_key(mallory_pair)
        .unwrap();
    let info = &mut world.group(group_id).info;
    info.keys[0].signature = Bytes(public.signature().to_vec());
    info.keys[0].created_by = mallory.signer();
    info.members.push(member(mallory.id(), true));
    info.memberships = [&mallory, &alice, &bob]
        .into_iter()
        .map(|app| {
            let membership = Membership {
                group_id,
                group_key_version: 1,
                user_id: app.id(),
                user_keys: digest(app),
                is_manager: true,
            };
            SignedMembership {
                key_version: 1,
                user_id: app.id(),
                is_manager: true,
                signature: Bytes(sign_membership(&membership, mallory_pair).to_vec()),
                signed_by: mallory.signer(),
            }
        })
        .collect();
    let mut bob = bob.on_new_device();
    assert_eq!(bob.keep_up(&mut world), 0);
}

/// Bob, who has been removed, replaces Alice's entry using the old key, with the help of the server.
fn replace_entry(is_hidden_first: bool, skipped: u64) -> Result<()> {
    let (mut world, mut alice, bob, id) = setup();
    let target = world
        .entries
        .iter()
        .find(|entry| entry.signed_by.user_id == alice.id())
        .unwrap()
        .clone();
    let changes = EntryChanges {
        saved: vec![EntryToSave {
            id: Some(target.id.to_string()),
            directory_id: id.to_string(),
            revision: target.revision + skipped,
            content: "replaced".to_owned(),
        }],
        deleted: Vec::new(),
    };
    let mut requests = bob.data.seal_changes(&bob.vault, &changes).unwrap();
    let late = requests.remove(0).saved.remove(0);
    alice.give(&mut world, id, &[(user(&alice), Permission::Manage)]);
    alice.keep_up(&mut world);

    if is_hidden_first {
        let nothing = world.answer_with(alice.id(), |_| false, |_, _| false);
        alice.receive(nothing).unwrap();
        assert!(alice.texts().is_empty());
        // An honest server can show it again
        let mut other = App {
            vault: alice.on_new_device().vault,
            data: std::mem::take(&mut alice.data),
        };
        other.sync(&world);
        assert_eq!(other.texts(), some(&BOTH));
        let nothing = world.answer_with(alice.id(), |_| false, |_, _| false);
        other.receive(nothing).unwrap();
        alice = other;
    }
    world.add_entry(SealedEntry {
        revision: late.revision,
        key_version: late.key_version,
        wrapped_key: Some(late.wrapped_key),
        content: Some(late.content),
        signature: late.signature,
        signed_by: bob.signer(),
        ..target
    });
    alice.receive(world.answer(alice.id()))
}

#[test]
fn removed_writer_can_not_replace_an_entry() {
    for is_hidden_first in [false, true] {
        for skipped in 0..3 {
            let result = replace_entry(is_hidden_first, skipped);
            assert_code(result, codes::OLDER_DATA);
        }
    }
}

#[test]
fn hidden_entry_can_not_come_back_as_an_older_one() {
    let (mut world, mut alice, _, id) = setup();
    let old = world.entries[0].clone();
    let changes = EntryChanges {
        saved: vec![EntryToSave {
            id: Some(old.id.to_string()),
            directory_id: id.to_string(),
            revision: old.revision,
            content: "new".to_owned(),
        }],
        deleted: Vec::new(),
    };
    let requests = alice.data.seal_changes(&alice.vault, &changes).unwrap();
    world.save(&alice, requests);
    alice.sync(&world);
    let nothing = world.answer_with(alice.id(), |_| false, |_, _| false);
    alice.receive(nothing).unwrap();
    world.add_entry(old);
    assert_code(alice.receive(world.answer(alice.id())), codes::OLDER_DATA);
}
