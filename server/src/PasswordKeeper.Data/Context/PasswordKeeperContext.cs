using System;
using System.Collections.Generic;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Entities;

namespace PasswordKeeper.Data.Context;

public partial class PasswordKeeperContext : DbContext
{
    public PasswordKeeperContext(DbContextOptions<PasswordKeeperContext> options)
        : base(options)
    {
    }

    public virtual DbSet<AuditLog> AuditLogs { get; set; }

    public virtual DbSet<DirectoryKeyShare> DirectoryKeyShares { get; set; }

    public virtual DbSet<DirectoryKeyVersion> DirectoryKeyVersions { get; set; }

    public virtual DbSet<DirectoryPermission> DirectoryPermissions { get; set; }

    public virtual DbSet<Entry> Entries { get; set; }

    public virtual DbSet<EntryRevision> EntryRevisions { get; set; }

    public virtual DbSet<GroupKey> GroupKeys { get; set; }

    public virtual DbSet<GroupKeyShare> GroupKeyShares { get; set; }

    public virtual DbSet<GroupMember> GroupMembers { get; set; }

    public virtual DbSet<GroupMembership> GroupMemberships { get; set; }

    public virtual DbSet<Invitation> Invitations { get; set; }

    public virtual DbSet<Role> Roles { get; set; }

    public virtual DbSet<ServerSecret> ServerSecrets { get; set; }

    public virtual DbSet<Session> Sessions { get; set; }

    public virtual DbSet<User> Users { get; set; }

    public virtual DbSet<UserCredential> UserCredentials { get; set; }

    public virtual DbSet<UserGroup> UserGroups { get; set; }

    public virtual DbSet<UserKey> UserKeys { get; set; }

    public virtual DbSet<UserSetting> UserSettings { get; set; }

    public virtual DbSet<VaultDirectory> VaultDirectories { get; set; }

    protected override void OnModelCreating(ModelBuilder modelBuilder)
    {
        modelBuilder.UseCollation("C");

        modelBuilder.Entity<AuditLog>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("audit_log_pkey");

            entity.ToTable("audit_log", "password_keeper");

            entity.Property(e => e.Id)
                .UseIdentityAlwaysColumn()
                .HasColumnName("id");
            entity.Property(e => e.ActorUserId).HasColumnName("actor_user_id");
            entity.Property(e => e.Details)
                .HasDefaultValueSql("'{}'::jsonb")
                .HasColumnType("jsonb")
                .HasColumnName("details");
            entity.Property(e => e.EventType).HasColumnName("event_type");
            entity.Property(e => e.OccurredAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("occurred_at");
            entity.Property(e => e.TargetId).HasColumnName("target_id");
            entity.Property(e => e.TargetType).HasColumnName("target_type");
        });

        modelBuilder.Entity<DirectoryKeyShare>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("directory_key_shares_pkey");

            entity.ToTable("directory_key_shares", "password_keeper");

            entity.HasIndex(e => new { e.DirectoryId, e.KeyVersion, e.UserKeyId, e.GroupKeyId }, "directory_key_shares_directory_id_key_version_user_key_id_g_key").IsUnique();

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.DirectoryId).HasColumnName("directory_id");
            entity.Property(e => e.GroupKeyId).HasColumnName("group_key_id");
            entity.Property(e => e.KeyVersion).HasColumnName("key_version");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.UserKeyId).HasColumnName("user_key_id");
            entity.Property(e => e.WrappedDirectoryKey).HasColumnName("wrapped_directory_key");

            entity.HasOne(d => d.Directory).WithMany(p => p.DirectoryKeyShares)
                .HasForeignKey(d => d.DirectoryId)
                .HasConstraintName("directory_key_shares_directory_id_fkey");

            entity.HasOne(d => d.GroupKey).WithMany(p => p.DirectoryKeyShares)
                .HasForeignKey(d => d.GroupKeyId)
                .OnDelete(DeleteBehavior.Cascade)
                .HasConstraintName("directory_key_shares_group_key_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.DirectoryKeyShareSignedByKeys)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("directory_key_shares_signed_by_key_id_fkey");

            entity.HasOne(d => d.UserKey).WithMany(p => p.DirectoryKeyShareUserKeys)
                .HasForeignKey(d => d.UserKeyId)
                .OnDelete(DeleteBehavior.Cascade)
                .HasConstraintName("directory_key_shares_user_key_id_fkey");
        });

        modelBuilder.Entity<DirectoryKeyVersion>(entity =>
        {
            entity.HasKey(e => new { e.DirectoryId, e.KeyVersion }).HasName("directory_key_versions_pkey");

            entity.ToTable("directory_key_versions", "password_keeper");

            entity.Property(e => e.DirectoryId).HasColumnName("directory_id");
            entity.Property(e => e.KeyVersion).HasColumnName("key_version");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.CreatedByKeyId).HasColumnName("created_by_key_id");

            entity.HasOne(d => d.CreatedByKey).WithMany(p => p.DirectoryKeyVersions)
                .HasForeignKey(d => d.CreatedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("directory_key_versions_created_by_key_id_fkey");

            entity.HasOne(d => d.Directory).WithMany(p => p.DirectoryKeyVersions)
                .HasForeignKey(d => d.DirectoryId)
                .HasConstraintName("directory_key_versions_directory_id_fkey");
        });

        modelBuilder.Entity<DirectoryPermission>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("directory_permissions_pkey");

            entity.ToTable("directory_permissions", "password_keeper");

            entity.HasIndex(e => new { e.DirectoryId, e.DirectoryKeyVersion, e.UserId, e.GroupId }, "directory_permissions_recipient_key").IsUnique();

            entity.HasIndex(e => e.GroupId, "ix_directory_permissions_group_id");

            entity.HasIndex(e => e.UserId, "ix_directory_permissions_user_id");

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.DirectoryId).HasColumnName("directory_id");
            entity.Property(e => e.DirectoryKeyVersion).HasColumnName("directory_key_version");
            entity.Property(e => e.GroupId).HasColumnName("group_id");
            entity.Property(e => e.GroupKeyVersion).HasColumnName("group_key_version");
            entity.Property(e => e.Permission).HasColumnName("permission");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.UserId).HasColumnName("user_id");

            entity.HasOne(d => d.Directory).WithMany(p => p.DirectoryPermissions)
                .HasForeignKey(d => d.DirectoryId)
                .HasConstraintName("directory_permissions_directory_id_fkey");

            entity.HasOne(d => d.Group).WithMany(p => p.DirectoryPermissions)
                .HasForeignKey(d => d.GroupId)
                .OnDelete(DeleteBehavior.Cascade)
                .HasConstraintName("directory_permissions_group_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.DirectoryPermissions)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("directory_permissions_signed_by_key_id_fkey");

            entity.HasOne(d => d.User).WithMany(p => p.DirectoryPermissions)
                .HasForeignKey(d => d.UserId)
                .OnDelete(DeleteBehavior.Cascade)
                .HasConstraintName("directory_permissions_user_id_fkey");
        });

        modelBuilder.Entity<Entry>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("entries_pkey");

            entity.ToTable("entries", "password_keeper");

            entity.HasIndex(e => new { e.DirectoryId, e.ChangeNumber }, "ux_entries_directory_id_change_number").IsUnique();

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.ChangeNumber).HasColumnName("change_number");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.DeletedAt).HasColumnName("deleted_at");
            entity.Property(e => e.DirectoryId).HasColumnName("directory_id");
            entity.Property(e => e.DirectoryKeyVersion).HasColumnName("directory_key_version");
            entity.Property(e => e.EncryptedContent).HasColumnName("encrypted_content");
            entity.Property(e => e.Revision)
                .HasDefaultValue(1L)
                .HasColumnName("revision");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.UpdatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("updated_at");
            entity.Property(e => e.WrappedEntryKey).HasColumnName("wrapped_entry_key");

            entity.HasOne(d => d.Directory).WithMany(p => p.Entries)
                .HasForeignKey(d => d.DirectoryId)
                .HasConstraintName("entries_directory_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.Entries)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("entries_signed_by_key_id_fkey");
        });

        modelBuilder.Entity<EntryRevision>(entity =>
        {
            entity.HasKey(e => new { e.EntryId, e.Revision }).HasName("entry_revisions_pkey");

            entity.ToTable("entry_revisions", "password_keeper");

            entity.Property(e => e.EntryId).HasColumnName("entry_id");
            entity.Property(e => e.Revision).HasColumnName("revision");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.DirectoryKeyVersion).HasColumnName("directory_key_version");
            entity.Property(e => e.EncryptedContent).HasColumnName("encrypted_content");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.WrappedEntryKey).HasColumnName("wrapped_entry_key");

            entity.HasOne(d => d.Entry).WithMany(p => p.EntryRevisions)
                .HasForeignKey(d => d.EntryId)
                .HasConstraintName("entry_revisions_entry_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.EntryRevisions)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("entry_revisions_signed_by_key_id_fkey");
        });

        modelBuilder.Entity<GroupKey>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("group_keys_pkey");

            entity.ToTable("group_keys", "password_keeper");

            entity.HasIndex(e => new { e.GroupId, e.KeyVersion }, "group_keys_group_id_key_version_key").IsUnique();

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.GroupId).HasColumnName("group_id");
            entity.Property(e => e.KemPublicKey).HasColumnName("kem_public_key");
            entity.Property(e => e.KeyVersion).HasColumnName("key_version");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");

            entity.HasOne(d => d.Group).WithMany(p => p.GroupKeys)
                .HasForeignKey(d => d.GroupId)
                .HasConstraintName("group_keys_group_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.GroupKeys)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("group_keys_signed_by_key_id_fkey");
        });

        modelBuilder.Entity<GroupKeyShare>(entity =>
        {
            entity.HasKey(e => new { e.GroupKeyId, e.UserKeyId }).HasName("group_key_shares_pkey");

            entity.ToTable("group_key_shares", "password_keeper");

            entity.Property(e => e.GroupKeyId).HasColumnName("group_key_id");
            entity.Property(e => e.UserKeyId).HasColumnName("user_key_id");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.WrappedPrivateKey).HasColumnName("wrapped_private_key");

            entity.HasOne(d => d.GroupKey).WithMany(p => p.GroupKeyShares)
                .HasForeignKey(d => d.GroupKeyId)
                .HasConstraintName("group_key_shares_group_key_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.GroupKeyShareSignedByKeys)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("group_key_shares_signed_by_key_id_fkey");

            entity.HasOne(d => d.UserKey).WithMany(p => p.GroupKeyShareUserKeys)
                .HasForeignKey(d => d.UserKeyId)
                .HasConstraintName("group_key_shares_user_key_id_fkey");
        });

        modelBuilder.Entity<GroupMember>(entity =>
        {
            entity.HasKey(e => new { e.GroupId, e.UserId }).HasName("group_members_pkey");

            entity.ToTable("group_members", "password_keeper");

            entity.HasIndex(e => e.UserId, "ix_group_members_user_id");

            entity.Property(e => e.GroupId).HasColumnName("group_id");
            entity.Property(e => e.UserId).HasColumnName("user_id");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.IsManager).HasColumnName("is_manager");

            entity.HasOne(d => d.Group).WithMany(p => p.GroupMembers)
                .HasForeignKey(d => d.GroupId)
                .HasConstraintName("group_members_group_id_fkey");

            entity.HasOne(d => d.User).WithMany(p => p.GroupMembers)
                .HasForeignKey(d => d.UserId)
                .HasConstraintName("group_members_user_id_fkey");
        });

        modelBuilder.Entity<GroupMembership>(entity =>
        {
            entity.HasKey(e => new { e.GroupId, e.KeyVersion, e.UserId }).HasName("group_memberships_pkey");

            entity.ToTable("group_memberships", "password_keeper");

            entity.HasIndex(e => e.UserId, "ix_group_memberships_user_id");

            entity.Property(e => e.GroupId).HasColumnName("group_id");
            entity.Property(e => e.KeyVersion).HasColumnName("key_version");
            entity.Property(e => e.UserId).HasColumnName("user_id");
            entity.Property(e => e.IsManager).HasColumnName("is_manager");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");

            entity.HasOne(d => d.Group).WithMany(p => p.GroupMemberships)
                .HasForeignKey(d => d.GroupId)
                .HasConstraintName("group_memberships_group_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.GroupMemberships)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("group_memberships_signed_by_key_id_fkey");

            entity.HasOne(d => d.User).WithMany(p => p.GroupMemberships)
                .HasForeignKey(d => d.UserId)
                .HasConstraintName("group_memberships_user_id_fkey");
        });

        modelBuilder.Entity<Invitation>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("invitations_pkey");

            entity.ToTable("invitations", "password_keeper");

            entity.HasIndex(e => e.TokenHash, "invitations_token_hash_key").IsUnique();

            entity.HasIndex(e => e.UserId, "ix_invitations_user_id");

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.ExpiresAt).HasColumnName("expires_at");
            entity.Property(e => e.GrantsAdmin).HasColumnName("grants_admin");
            entity.Property(e => e.TokenHash).HasColumnName("token_hash");
            entity.Property(e => e.UsedAt).HasColumnName("used_at");
            entity.Property(e => e.UserId).HasColumnName("user_id");

            entity.HasOne(d => d.User).WithMany(p => p.Invitations)
                .HasForeignKey(d => d.UserId)
                .HasConstraintName("invitations_user_id_fkey");
        });

        modelBuilder.Entity<Role>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("roles_pkey");

            entity.ToTable("roles", "password_keeper");

            entity.HasIndex(e => e.RoleName, "roles_role_name_key").IsUnique();

            entity.Property(e => e.Id)
                .ValueGeneratedNever()
                .HasColumnName("id");
            entity.Property(e => e.RoleName).HasColumnName("role_name");
        });

        modelBuilder.Entity<ServerSecret>(entity =>
        {
            entity.HasKey(e => e.SecretName).HasName("server_secrets_pkey");

            entity.ToTable("server_secrets", "password_keeper");

            entity.Property(e => e.SecretName).HasColumnName("secret_name");
            entity.Property(e => e.SecretValue).HasColumnName("secret_value");
        });

        modelBuilder.Entity<Session>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("sessions_pkey");

            entity.ToTable("sessions", "password_keeper");

            entity.HasIndex(e => e.UserId, "ix_sessions_user_id");

            entity.HasIndex(e => e.AccessTokenHash, "sessions_access_token_hash_key").IsUnique();

            entity.HasIndex(e => e.PreviousRefreshTokenHash, "sessions_previous_refresh_token_hash_key").IsUnique();

            entity.HasIndex(e => e.RefreshTokenHash, "sessions_refresh_token_hash_key").IsUnique();

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.AccessExpiresAt).HasColumnName("access_expires_at");
            entity.Property(e => e.AccessTokenHash).HasColumnName("access_token_hash");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.DeviceName).HasColumnName("device_name");
            entity.Property(e => e.PreviousRefreshTokenHash).HasColumnName("previous_refresh_token_hash");
            entity.Property(e => e.RefreshExpiresAt).HasColumnName("refresh_expires_at");
            entity.Property(e => e.RefreshTokenHash).HasColumnName("refresh_token_hash");
            entity.Property(e => e.RevokedAt).HasColumnName("revoked_at");
            entity.Property(e => e.UserId).HasColumnName("user_id");

            entity.HasOne(d => d.User).WithMany(p => p.Sessions)
                .HasForeignKey(d => d.UserId)
                .HasConstraintName("sessions_user_id_fkey");
        });

        modelBuilder.Entity<User>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("users_pkey");

            entity.ToTable("users", "password_keeper");

            entity.HasIndex(e => e.UserName, "users_user_name_key").IsUnique();

            entity.HasIndex(e => e.RoleId, "ux_users_single_admin")
                .IsUnique()
                .HasFilter("(role_id = 1)");

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.DisplayName).HasColumnName("display_name");
            entity.Property(e => e.RoleId).HasColumnName("role_id");
            entity.Property(e => e.Status)
                .HasDefaultValueSql("'invited'::text")
                .HasColumnName("status");
            entity.Property(e => e.UpdatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("updated_at");
            entity.Property(e => e.UserName).HasColumnName("user_name");

            entity.HasOne(d => d.Role).WithOne(p => p.User)
                .HasForeignKey<User>(d => d.RoleId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("users_role_id_fkey");
        });

        modelBuilder.Entity<UserCredential>(entity =>
        {
            entity.HasKey(e => e.UserId).HasName("user_credentials_pkey");

            entity.ToTable("user_credentials", "password_keeper");

            entity.Property(e => e.UserId)
                .ValueGeneratedNever()
                .HasColumnName("user_id");
            entity.Property(e => e.AuthKeyHash).HasColumnName("auth_key_hash");
            entity.Property(e => e.KdfIterations).HasColumnName("kdf_iterations");
            entity.Property(e => e.KdfMemoryKib).HasColumnName("kdf_memory_kib");
            entity.Property(e => e.KdfParallelism).HasColumnName("kdf_parallelism");
            entity.Property(e => e.KdfSalt).HasColumnName("kdf_salt");
            entity.Property(e => e.RecoveryAuthKeyHash).HasColumnName("recovery_auth_key_hash");
            entity.Property(e => e.RecoveryWrappedUserKey).HasColumnName("recovery_wrapped_user_key");
            entity.Property(e => e.TotpSecretProtected).HasColumnName("totp_secret_protected");
            entity.Property(e => e.UpdatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("updated_at");
            entity.Property(e => e.WrappedUserKey).HasColumnName("wrapped_user_key");

            entity.HasOne(d => d.User).WithOne(p => p.UserCredential)
                .HasForeignKey<UserCredential>(d => d.UserId)
                .HasConstraintName("user_credentials_user_id_fkey");
        });

        modelBuilder.Entity<UserGroup>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("user_groups_pkey");

            entity.ToTable("user_groups", "password_keeper");

            entity.HasIndex(e => e.GroupName, "ux_user_groups_group_name")
                .IsUnique()
                .HasFilter("(deleted_at IS NULL)");

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.AccessRevision).HasColumnName("access_revision");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.CurrentKeyVersion).HasColumnName("current_key_version");
            entity.Property(e => e.DeletedAt).HasColumnName("deleted_at");
            entity.Property(e => e.GroupName).HasColumnName("group_name");
            entity.Property(e => e.NeedsNewKey).HasColumnName("needs_new_key");
        });

        modelBuilder.Entity<UserKey>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("user_keys_pkey");

            entity.ToTable("user_keys", "password_keeper");

            entity.HasIndex(e => new { e.UserId, e.KeyVersion }, "user_keys_user_id_key_version_key").IsUnique();

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.KemPublicKey).HasColumnName("kem_public_key");
            entity.Property(e => e.KeyVersion).HasColumnName("key_version");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SigningPublicKey).HasColumnName("signing_public_key");
            entity.Property(e => e.UserId).HasColumnName("user_id");
            entity.Property(e => e.WrappedPrivateKeys).HasColumnName("wrapped_private_keys");

            entity.HasOne(d => d.User).WithMany(p => p.UserKeys)
                .HasForeignKey(d => d.UserId)
                .HasConstraintName("user_keys_user_id_fkey");
        });

        modelBuilder.Entity<UserSetting>(entity =>
        {
            entity.HasKey(e => e.UserId).HasName("user_settings_pkey");

            entity.ToTable("user_settings", "password_keeper");

            entity.Property(e => e.UserId)
                .ValueGeneratedNever()
                .HasColumnName("user_id");
            entity.Property(e => e.EncryptedSettings).HasColumnName("encrypted_settings");
            entity.Property(e => e.Revision)
                .HasDefaultValue(1L)
                .HasColumnName("revision");
            entity.Property(e => e.UpdatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("updated_at");

            entity.HasOne(d => d.User).WithOne(p => p.UserSetting)
                .HasForeignKey<UserSetting>(d => d.UserId)
                .HasConstraintName("user_settings_user_id_fkey");
        });

        modelBuilder.Entity<VaultDirectory>(entity =>
        {
            entity.HasKey(e => e.Id).HasName("vault_directories_pkey");

            entity.ToTable("vault_directories", "password_keeper");

            entity.HasIndex(e => e.OwnerUserId, "ix_vault_directories_owner_user_id");

            entity.Property(e => e.Id)
                .HasDefaultValueSql("uuidv7()")
                .HasColumnName("id");
            entity.Property(e => e.AccessRevision).HasColumnName("access_revision");
            entity.Property(e => e.ChangeNumber).HasColumnName("change_number");
            entity.Property(e => e.CreatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("created_at");
            entity.Property(e => e.CurrentKeyVersion)
                .HasDefaultValue(1)
                .HasColumnName("current_key_version");
            entity.Property(e => e.EncryptedProperties).HasColumnName("encrypted_properties");
            entity.Property(e => e.NeedsNewKey).HasColumnName("needs_new_key");
            entity.Property(e => e.OwnerUserId).HasColumnName("owner_user_id");
            entity.Property(e => e.Revision)
                .HasDefaultValue(1L)
                .HasColumnName("revision");
            entity.Property(e => e.Signature).HasColumnName("signature");
            entity.Property(e => e.SignedByKeyId).HasColumnName("signed_by_key_id");
            entity.Property(e => e.UpdatedAt)
                .HasDefaultValueSql("now()")
                .HasColumnName("updated_at");

            entity.HasOne(d => d.OwnerUser).WithMany(p => p.VaultDirectories)
                .HasForeignKey(d => d.OwnerUserId)
                .OnDelete(DeleteBehavior.Cascade)
                .HasConstraintName("vault_directories_owner_user_id_fkey");

            entity.HasOne(d => d.SignedByKey).WithMany(p => p.VaultDirectories)
                .HasForeignKey(d => d.SignedByKeyId)
                .OnDelete(DeleteBehavior.ClientSetNull)
                .HasConstraintName("vault_directories_signed_by_key_id_fkey");
        });

        OnModelCreatingPartial(modelBuilder);
    }

    partial void OnModelCreatingPartial(ModelBuilder modelBuilder);
}
