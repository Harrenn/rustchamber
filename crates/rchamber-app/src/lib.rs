pub mod action;
pub mod attachments;
pub mod backend;
pub mod connections;
pub mod extensions;
pub mod files;
pub mod format;
pub mod live;
pub mod oneshot;
pub mod search;
pub mod snippets;
pub mod state;
pub mod vault;
pub mod walkthrough;
pub mod workspace;

pub use action::{
    Action, BackendEvent, BootConnection, BootOutcome, BootTarget, CapabilityPrompt, CliStatus,
    Connection, ExecutionState, GitAppliedOp, GitFileOp, LaunchConfig, LiveEvent, ToastKind,
    TrackedProject,
};
pub use backend::{ActionSink, Backend, Wake};
pub use connections::{
    CONNECTIONS_VERSION, ConnectionDraft, ConnectionKind, ConnectionSecrets, ConnectionsStore,
    LEGACY_SETTINGS_SECRET_ACCOUNT, LOCAL_SERVER_KEY, LegacySettingsSecretOutcome, SavedConnection,
    SecretSaveOutcome, SecretStorageStatus, SecretSyncReport, adopt_legacy_settings_password,
    apply_connection_save, connection_secret_account, connection_target_changed,
    delete_connection_secret, resolve_connection_password, secret_storage_status, server_key,
    sync_secrets,
};
pub use files::{
    ContentHit, ContentSearchOptions, ContentSearchOutcome, FileOpDone, FileTreeOp, IgnoreRules,
    apply_file_op, resolve_in_root, search_contents, validate_entry_name,
};
pub use search::{
    IndexedMessage, IndexedSession, SearchHit, SearchIndexStatus, SearchScope, SearchStore,
    default_search_path, extract_indexed_messages, snippet_around,
};
pub use state::{
    AppModel, BinaryCheckState, BootState, Chat, GitBlob, GitBranchView, GitView,
    PendingPermission, ProbeState, Startup, Toast, now_ms,
};
pub use walkthrough::{
    StoredWalkthrough, Walkthrough, WalkthroughError, WalkthroughPayload, WalkthroughSource,
};
pub use workspace::{
    DisplayPrefs, PinnedList, ProjectEntry, ProjectSort, SessionGrouping, WORKSPACE_VERSION,
    WorkspaceStore,
};
