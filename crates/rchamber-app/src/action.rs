use rchamber_api::ProbeStatus;
use rchamber_api::PromptFile;
use rchamber_api::models::{
    FileDiff, FileEntry, McpServer, Model, ModelRef, PermissionRequest, Project, ServerInfo,
    Session, VcsInfo,
};
use serde_json::Value;

use crate::connections::{ConnectionDraft, ConnectionKind, SavedConnection};
use crate::files::{ContentHit, FileTreeOp};
use crate::search::{SearchHit, SearchIndexStatus, SearchScope};

/// What a boot resolution is trying to connect to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BootTarget {
    /// The managed local OpenCode server started by RustChamber.
    Local,
    /// A saved connection id in `connections.json`.
    Connection(String),
}

/// Result of checking for the local OpenCode CLI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CliStatus {
    #[default]
    Missing,
    Found {
        path: String,
        version: String,
    },
    Unsupported {
        path: String,
        version: String,
        major: u64,
    },
    NotRunnable {
        path: String,
        reason: String,
    },
}

/// Identity of a saved connection used by the boot outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootConnection {
    pub id: String,
    pub name: String,
    pub kind: ConnectionKind,
    pub endpoint: Option<String>,
    pub ssh: Option<String>,
}

/// Typed result of one boot attempt. Computed in the backend actor; the UI
/// never performs network or process I/O to derive it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootOutcome {
    pub target: BootTarget,
    pub connection: Option<BootConnection>,
    /// The requested saved connection no longer exists in the store.
    pub missing: bool,
    pub status: ProbeStatus,
    pub cli: CliStatus,
    pub server_version: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TrackedProject {
    pub directory: String,
    pub since: f64,
}

/// Pending per-project capability prompt shown in the UI modal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityPrompt {
    pub extension_id: String,
    pub capability: String,
    /// Project display path (canonical directory).
    pub project: String,
    /// Grant scope key (full project id, or the directory until the app sends context).
    pub project_id: String,
    pub request_id: u64,
}

#[derive(Clone, Debug)]
pub enum Action {
    SetTrackedProjects(Vec<TrackedProject>),
    /// Active project directory/key used to resolve project-scoped extension grants.
    /// Legacy form: the value is used as both scope key and display path.
    SetActiveProject(Option<String>),
    /// Preferred form: full project id (e.g. `dir:<server>:<canonical>`) used
    /// as the grant scope key plus the canonical directory shown to the user.
    SetActiveProjectContext {
        id: Option<String>,
        directory: Option<String>,
    },
    /// Enable or pause backend audit logging.
    SetAuditEnabled(bool),
    /// Latest viewer selection snapshot (`ViewerSelection` JSON), or `None`
    /// when the selection was cleared.
    SetViewerSelection(Option<Value>),
    SelectSession(String),
    CreateSession {
        directory: String,
        prompt: Option<String>,
        files: Vec<PromptFile>,
        model: Option<ModelRef>,
        agent: Option<String>,
        allow_all: bool,
    },
    Send {
        session_id: String,
        text: String,
        files: Vec<PromptFile>,
        delivery: String,
    },
    LoadInbox(String),
    CancelInbox {
        session_id: String,
        inbox_id: String,
    },
    SetInboxDelivery {
        session_id: String,
        inbox_id: String,
        delivery: String,
    },
    ReorderInbox {
        session_id: String,
        inbox_ids: Vec<String>,
    },
    Interrupt(String),
    RenameSession {
        id: String,
        title: String,
    },
    DeleteSession(String),
    ArchiveSession {
        id: String,
        archived: bool,
    },
    SetSessionPinned {
        id: String,
        pinned: bool,
    },
    SetSessionWork {
        id: String,
        work: bool,
    },
    SetSessionPermissions {
        id: String,
        allow_all: bool,
    },
    MarkSessionViewed(String),
    MarkAllSessionsViewed(Vec<String>),
    MoveSession {
        id: String,
        directory: String,
    },
    ArchiveSessions {
        ids: Vec<String>,
        archived: bool,
    },
    DeleteSessions(Vec<String>),
    SwitchModel {
        session_id: String,
        model: ModelRef,
    },
    SwitchAgent {
        session_id: String,
        agent: String,
    },
    ReplyPermission {
        session_id: String,
        request_id: String,
        decision: String,
        /// Optional reason passed to the agent when denying a request.
        message: Option<String>,
    },
    /// Create a child session from this session's history before `before`.
    ForkSession {
        session_id: String,
        before: String,
    },
    /// Revert the conversation to before `message_id`, optionally reverting
    /// file changes captured at that boundary.
    RevertSession {
        session_id: String,
        message_id: String,
        files: bool,
    },
    /// Undo a staged revert by clearing the session's revert boundary.
    ClearRevert {
        session_id: String,
    },
    SetWorkspace(String),
    LoadOlder(String),
    LoadSessionPreview(String),
    LoadDiff(String),
    LoadDirectory(String),
    LoadFile(String),
    SearchFiles(String),
    ConnectServer {
        id: Option<String>,
    },
    SaveConnection {
        draft: ConnectionDraft,
    },
    /// Save or update a connection draft, make it active, and resolve boot.
    ConnectDraft {
        draft: ConnectionDraft,
    },
    DeleteConnection {
        id: String,
    },
    /// Re-probe, re-launch, or reconnect the given target and emit a fresh
    /// [`BackendEvent::BootOutcome`].
    ResolveBoot {
        target: BootTarget,
    },
    /// Probe a connection draft without saving it.
    ProbeConnection {
        draft: ConnectionDraft,
        request_id: u64,
    },
    /// Validate a user-picked OpenCode binary (`--version` major 2).
    ValidateBinary {
        path: String,
        request_id: u64,
    },
    /// Use (or clear) a custom local OpenCode binary and reconnect.
    SetOpencodeBinary {
        path: Option<String>,
    },
    InstallExtension {
        path: String,
    },
    InstallExtensionUrl {
        url: String,
    },
    ApproveExtension {
        id: String,
        grants: Vec<String>,
    },
    /// Approve one requested capability for one project, or everywhere.
    ApproveExtensionCapability {
        extension_id: String,
        capability: String,
        project: String,
        global: bool,
    },
    /// Decline a capability prompt; the capability stays denied until asked again.
    DenyExtensionCapability {
        extension_id: String,
        capability: String,
        project: String,
    },
    /// Revoke a global (`project: None`) or project-scoped grant.
    RevokeExtensionGrant {
        extension_id: String,
        capability: String,
        project: Option<String>,
    },
    SetExtensionEnabled {
        id: String,
        enabled: bool,
    },
    RemoveExtension(String),
    ReloadExtension(String),
    ExtensionCall {
        id: String,
        call_id: String,
        method: String,
        args: Vec<Value>,
    },
    ExtensionMentions {
        query: String,
    },
    ExtensionBlock {
        name: String,
        args: Vec<String>,
    },
    ExtensionCommand {
        id: String,
        name: String,
        args: String,
    },
    ExtensionAction {
        id: String,
        action: String,
        item: Value,
    },
    ExtensionStatusRefresh,
    SetExtensionAppearance {
        theme: String,
        locale: String,
    },
    LoadExtensionStore {
        force: bool,
    },
    InstallStoreExtension {
        id: String,
    },
    UpdateStoreExtension {
        id: String,
    },
    Reconnect,
    Shutdown,
    GitRefresh {
        workspace: String,
        request_id: u64,
    },
    GitApplyHunk {
        workspace: String,
        request_id: u64,
        file: String,
        patch: String,
        reverse: bool,
    },
    GitApplyLines {
        workspace: String,
        request_id: u64,
        file: String,
        patch: String,
        reverse: bool,
    },
    GitApplyPatch {
        workspace: String,
        request_id: u64,
        file: String,
        patch: String,
        reverse: bool,
    },
    GitFileAction {
        workspace: String,
        request_id: u64,
        paths: Vec<String>,
        operation: GitFileOp,
    },
    GitBlob {
        workspace: String,
        request_id: u64,
        spec: String,
    },
    /// Query the local message index.
    SearchMessages {
        query: String,
        scope: SearchScope,
        request_id: u64,
    },
    /// Refresh the indexing status shown in Settings.
    RefreshSearchStatus,
    /// Clear the message index and index every known session again.
    ReindexSearch,
    /// Remove all indexed sessions and messages.
    ClearSearchIndex,
    /// Bounded local content search for the palette `#` mode.
    SearchFileContents {
        root: String,
        query: String,
        include_hidden: bool,
        include_ignored: bool,
        request_id: u64,
    },
    /// One local file-tree mutation (create, rename, delete).
    FileTreeOp {
        workspace: String,
        op: FileTreeOp,
        request_id: u64,
    },
    /// Read-only comparison of `HEAD` against a base branch (`base...HEAD`).
    /// `base: None` auto-detects the upstream merge-base and lists local
    /// branches so the UI can offer a picker when no upstream exists.
    GitBranchDiff {
        workspace: String,
        request_id: u64,
        base: Option<String>,
    },
    /// Draft a commit message from the staged diff only. Runs one explicit
    /// one-shot model request; never called automatically.
    DraftCommitMessage {
        workspace: String,
        request_id: u64,
        model: Option<ModelRef>,
    },
    /// Verify a stored GitHub token by reading the authenticated user.
    GitHubTestConnection {
        request_id: u64,
    },
    /// Look up the pull request for `branch` plus checks and review comments.
    GitHubRefreshPr {
        workspace: String,
        request_id: u64,
        branch: String,
    },
    /// Create a pull request for `branch`. When `push_first` is set the
    /// branch is pushed first and that push is journaled like any other
    /// network operation.
    GitHubCreatePr {
        workspace: String,
        request_id: u64,
        branch: String,
        title: String,
        body: String,
        base: String,
        draft: bool,
        push_first: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitFileOp {
    Stage,
    Unstage,
    Discard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitAppliedOp {
    Hunk { reverse: bool },
    Lines { reverse: bool },
    Patch { reverse: bool },
    File(GitFileOp),
}

#[derive(Clone, Debug)]
pub enum BackendEvent {
    Connection(Connection),
    BootOutcome(Box<BootOutcome>),
    ProbeResult {
        request_id: u64,
        status: ProbeStatus,
    },
    BinaryValidated {
        request_id: u64,
        path: String,
        result: Result<String, String>,
    },
    Server(Box<ServerInfo>),
    Sessions(Vec<Session>),
    SessionUpsert(Box<Session>),
    SessionActivated(Box<Session>),
    SessionRemoved(String),
    Messages {
        session_id: String,
        messages: Vec<rchamber_api::models::Message>,
    },
    OlderMessages {
        session_id: String,
        messages: Vec<rchamber_api::models::Message>,
        next: Option<String>,
    },
    Live(LiveEvent),
    Models(Vec<Model>),
    Providers(Vec<rchamber_api::models::Provider>),
    Agents(Vec<rchamber_api::models::Agent>),
    Commands(Vec<rchamber_api::models::Command>),
    Projects {
        connection: Option<String>,
        projects: Vec<Project>,
    },
    SessionMetadataUpdated(Box<Session>),
    SessionViewed {
        id: String,
        idle: f64,
    },
    SessionPreview {
        id: String,
        text: String,
    },
    Permissions {
        session_id: String,
        requests: Vec<PermissionRequest>,
    },
    Diff {
        session_id: String,
        files: Vec<FileDiff>,
    },
    Vcs(Option<VcsInfo>),
    Files {
        path: String,
        entries: Vec<FileEntry>,
    },
    FileContents {
        path: String,
        bytes: Vec<u8>,
    },
    FileSearch {
        query: String,
        entries: Vec<FileEntry>,
    },
    Skills(Vec<rchamber_api::models::Skill>),
    Mcp(Vec<McpServer>),
    Snippets(Vec<crate::snippets::Snippet>),
    Toast {
        kind: ToastKind,
        message: String,
    },
    PromptQueued {
        session_id: String,
    },
    Inbox {
        session_id: String,
        items: Vec<serde_json::Value>,
    },
    WorkspaceChanged(String),
    Connections {
        connections: Vec<SavedConnection>,
        active: Option<String>,
    },
    Extensions(Vec<rchamber_ext::InstalledExtension>),
    ExtensionInstalled {
        extension_id: String,
    },
    ExtensionResult {
        call_id: String,
        extension_id: String,
        method: String,
        value: serde_json::Value,
    },
    ExtensionBlock {
        key: String,
        widgets: Vec<rchamber_ext::Widget>,
    },
    ExtensionMentions {
        extension_id: String,
        rows: Vec<crate::extensions::MentionRow>,
    },
    ExtensionError {
        call_id: String,
        extension_id: String,
        method: String,
        message: String,
    },
    ExtensionLog {
        extension_id: String,
        level: String,
        message: String,
    },
    ExtensionCompose {
        text: String,
        send: bool,
    },
    ExtensionAttach {
        provider_id: String,
        id: String,
        title: String,
        url: Option<String>,
    },
    ExtensionBadge {
        id: String,
        count: Option<i64>,
    },
    ExtensionOpenSession(String),
    ExtensionClipboard(String),
    ExtensionContextAttachment {
        text: String,
        name: Option<String>,
        description: Option<String>,
    },
    ExtensionOpenUrl(String),
    ExtensionStoreLoading,
    ExtensionStore {
        entries: Vec<rchamber_ext::StoreEntry>,
        index_url: String,
    },
    ExtensionStoreError {
        message: String,
    },
    ExtensionStoreBusy {
        id: String,
        busy: bool,
    },
    /// An extension needs a capability that is not covered by a global or
    /// active-project grant. The triggering call was denied until the user
    /// answers with ApproveExtensionCapability / DenyExtensionCapability.
    CapabilityRequest {
        extension_id: String,
        capability: String,
        /// Project display path (canonical directory) for the prompt UI.
        project: String,
        /// Grant scope key (full project id) that approvals/denials target.
        project_id: String,
        request_id: u64,
    },
    GitLoaded {
        workspace: String,
        request_id: u64,
        root: Option<String>,
        snapshot: Result<rchamber_git::GitSnapshot, String>,
    },
    GitApplied {
        workspace: String,
        request_id: u64,
        file: String,
        operation: GitAppliedOp,
        error: Option<String>,
        snapshot: Option<rchamber_git::GitSnapshot>,
    },
    GitBlobLoaded {
        workspace: String,
        request_id: u64,
        spec: String,
        result: Result<Vec<u8>, String>,
    },
    SearchResults {
        request_id: u64,
        query: String,
        scope: SearchScope,
        hits: Vec<SearchHit>,
    },
    SearchStatus(SearchIndexStatus),
    FileContentSearch {
        request_id: u64,
        query: String,
        hits: Vec<ContentHit>,
        done: bool,
        truncated: bool,
        error: Option<String>,
    },
    FileTreeApplied {
        workspace: String,
        request_id: u64,
        message: String,
        path: Option<String>,
        removed_prefix: Option<String>,
        renamed_from: Option<String>,
        refresh: Vec<String>,
        error: Option<String>,
    },
    GitBranchLoaded {
        workspace: String,
        request_id: u64,
        upstream: Option<String>,
        merge_base: Option<String>,
        branches: Vec<String>,
        /// Base revision the diff was computed against (`None` when waiting
        /// for the user to pick one).
        base: Option<String>,
        /// Human label for the base ("origin/main" or the picked branch).
        label: Option<String>,
        files: Vec<rchamber_git::NativeFileDiff>,
        truncated: bool,
        error: Option<String>,
    },
    CommitMessageDrafted {
        workspace: String,
        request_id: u64,
        result: Result<crate::commit_message::CommitDraft, String>,
        model: Option<ModelRef>,
        /// The staged diff exceeded the 32 KiB bound and was truncated.
        truncated: bool,
    },
    GitHubConnectionTested {
        request_id: u64,
        result: Result<String, String>,
    },
    GitHubPrLoaded {
        workspace: String,
        request_id: u64,
        branch: String,
        result: Result<Option<crate::github::PullStatus>, String>,
        checked_at_ms: i64,
    },
    GitHubPrCreated {
        workspace: String,
        request_id: u64,
        branch: String,
        result: Result<crate::github::PullStatus, String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Ready,
    Reconnecting(String),
    Failed(String),
    Disconnected,
}

#[derive(Clone, Debug)]
pub enum LiveEvent {
    TransportConnected,
    TransportDisconnected(String),
    SessionsDirty,
    SessionRenamed {
        session_id: String,
        title: String,
    },
    SessionDeleted {
        session_id: String,
    },
    SessionViewed {
        session_id: String,
        idle: f64,
    },
    SessionPermissions {
        session_id: String,
        permissions: Value,
    },
    SessionModel {
        session_id: String,
        model: ModelRef,
    },
    SessionAgent {
        session_id: String,
        agent: String,
    },
    Execution {
        session_id: String,
        state: ExecutionState,
        error: Option<rchamber_api::models::StructuredError>,
    },
    StepStarted {
        session_id: String,
        message_id: String,
        agent: Option<String>,
        model: Option<ModelRef>,
    },
    StepEnded {
        session_id: String,
        message_id: String,
        cost: f64,
        tokens: Option<rchamber_api::models::TokenUsage>,
        finish: Option<String>,
    },
    StepFailed {
        session_id: String,
        message_id: String,
        error: Option<rchamber_api::models::StructuredError>,
    },
    TextDelta {
        session_id: String,
        message_id: String,
        ordinal: usize,
        delta: String,
    },
    TextEnded {
        session_id: String,
        message_id: String,
        ordinal: usize,
        text: String,
    },
    ReasoningDelta {
        session_id: String,
        message_id: String,
        ordinal: usize,
        delta: String,
    },
    ReasoningEnded {
        session_id: String,
        message_id: String,
        ordinal: usize,
        text: String,
    },
    ToolInputStarted {
        session_id: String,
        message_id: String,
        tool_id: String,
        name: String,
    },
    ToolInputDelta {
        session_id: String,
        message_id: String,
        tool_id: String,
        delta: String,
    },
    ToolInputEnded {
        session_id: String,
        message_id: String,
        tool_id: String,
        text: String,
    },
    ToolCalled {
        session_id: String,
        message_id: String,
        tool_id: String,
        name: String,
        input: serde_json::Value,
        executed: bool,
    },
    ToolProgress {
        session_id: String,
        message_id: String,
        tool_id: String,
        metadata: serde_json::Value,
    },
    ToolSuccess {
        session_id: String,
        message_id: String,
        tool_id: String,
        content: Vec<rchamber_api::models::ToolContent>,
        executed: bool,
    },
    ToolFailed {
        session_id: String,
        message_id: String,
        tool_id: String,
        error: Option<rchamber_api::models::StructuredError>,
        content: Vec<rchamber_api::models::ToolContent>,
    },
    PermissionAsked(PermissionRequest),
    PermissionReplied {
        session_id: String,
        request_id: String,
    },
    MessagesDirty {
        session_id: String,
    },
    InboxDelivered {
        session_id: String,
    },
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionState {
    Started,
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Clone, Debug, Default)]
pub struct LaunchConfig {
    pub workspace: Option<String>,
    pub endpoint: Option<String>,
    pub password: Option<String>,
    pub ssh: Option<String>,
    pub ssh_directory: Option<String>,
    pub opencode_binary: Option<String>,
    pub audit_enabled: bool,
}
