use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub role: UserRole,
    pub is_email_verified: bool,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Ban/suspension fields
    pub banned_until: Option<DateTime<Utc>>,
    pub ban_reason: Option<String>,
    pub banned_by: Option<Uuid>,
    // Gamification fields
    pub total_xp: i64,
    pub current_level: i32,
    pub streak_days: i32,
    pub streak_frozen: Option<bool>,
    pub last_activity_at: Option<DateTime<Utc>>,
    // Karma (gamification)
    pub karma: i64,
    // Warning/moderation system
    pub warning_level: String,
    pub warning_count: i32,
    // Presence (online status)
    pub is_online: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "user_role", rename_all = "lowercase")]
#[derive(Default)]
pub enum UserRole {
    #[default]
    User,
    Moderator,
    Admin,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "report_target", rename_all = "lowercase")]
pub enum ReportTarget {
    Thread,
    Post,
    User,
    Category,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReportReason {
    Spam,
    Harassment,
    InappropriateContent,
    Misinformation,
    OffTopic,
    Flamebait,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "report_status", rename_all = "lowercase")]
pub enum ReportStatus {
    Pending,
    Resolved,
    Dismissed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "thread_type", rename_all = "snake_case")]
#[derive(Default)]
pub enum ThreadType {
    #[default]
    Discussion,
    Question,
    Poll,
    Article,
}


impl ThreadType {
    pub fn to_str(self) -> &'static str {
        match self {
            Self::Discussion => "discussion",
            Self::Question => "question",
            Self::Poll => "poll",
            Self::Article => "article",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "vote_type", rename_all = "lowercase")]
pub enum VoteType {
    Up,
    Down,
    Helpful,
    Funny,
    Insightful,
    Controversial,
}

impl VoteType {
    pub fn xp_weight(&self) -> i64 {
        match self {
            VoteType::Up => 1,
            VoteType::Down => 0,
            VoteType::Helpful => 2,
            VoteType::Funny => 1,
            VoteType::Insightful => 3,
            VoteType::Controversial => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "reaction_type", rename_all = "snake_case")]
pub enum ReactionType {
    Like,
    Love,
    Useful,
    Funny,
    Disagree,
    Celebrate,
    Fire,
    ThumbsUp,
    ThumbsDown,
    Surprised,
    Laughing,
    Heart,
    Star,
    Idea,
    Question,
}

impl ReactionType {
    pub fn to_str(self) -> &'static str {
        match self {
            Self::Like => "like",
            Self::Love => "love",
            Self::Useful => "useful",
            Self::Funny => "funny",
            Self::Disagree => "disagree",
            Self::Celebrate => "celebrate",
            Self::Fire => "fire",
            Self::ThumbsUp => "thumbs_up",
            Self::ThumbsDown => "thumbs_down",
            Self::Surprised => "surprised",
            Self::Laughing => "laughing",
            Self::Heart => "heart",
            Self::Star => "star",
            Self::Idea => "idea",
            Self::Question => "question",
        }
    }

    pub fn xp_weight(&self) -> i64 {
        match self {
            Self::Like => 2,
            Self::Love => 3,
            Self::Useful => 5,
            Self::Funny => 1,
            Self::Disagree => 0,
            Self::Celebrate => 3,
            Self::Fire => 2,
            Self::ThumbsUp => 1,
            Self::ThumbsDown => 0,
            Self::Surprised => 2,
            Self::Laughing => 3,
            Self::Heart => 5,
            Self::Star => 2,
            Self::Idea => 3,
            Self::Question => 1,
        }
    }
}

impl std::fmt::Display for ReactionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_str())
    }
}

impl std::str::FromStr for ReactionType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "like" => Ok(Self::Like),
            "love" => Ok(Self::Love),
            "useful" => Ok(Self::Useful),
            "funny" => Ok(Self::Funny),
            "disagree" => Ok(Self::Disagree),
            _ => Err(format!("Invalid reaction type: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Forum {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub thread_count: i64,
    pub post_count: i64,
    pub last_post_at: Option<DateTime<Utc>>,
    pub last_post_id: Option<Uuid>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ThreadPrefix {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub color: String,
    pub is_required: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Thread {
    pub id: Uuid,
    pub category_id: Uuid,
    pub forum_id: Option<Uuid>,
    pub author_id: Uuid,
    pub title: String,
    pub slug: String,
    pub content: String,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub view_count: i64,
    pub reply_count: i64,
    pub last_activity_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Phase 1: Thread types and prefixes
    pub thread_type: ThreadType,
    pub prefix_id: Option<Uuid>,
    pub solution_post_id: Option<Uuid>,
    pub poll_options: Option<serde_json::Value>,
    pub poll_closes_at: Option<DateTime<Utc>>,
    pub poll_public_votes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Post {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub author_id: Uuid,
    pub content: String,
    pub is_solution: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Phase 1: Vote counts for question type
    pub up_votes: i32,
    pub down_votes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PostWithAuthor {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub post: Post,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_avatar_url: Option<String>,
    pub author_role: UserRole,
    // Phase 1: Vote info
    pub user_vote: Option<VoteType>,
    // Phase 2: Reaction info
    pub user_reaction: Option<ReactionType>,
    pub reaction_counts: Option<serde_json::Value>, // { "like": 5, "love": 3, ... }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ThreadWithDetails {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub thread: Thread,
    pub category_name: String,
    pub category_slug: String,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_avatar_url: Option<String>,
    // Phase 1: Prefix info
    pub prefix_name: Option<String>,
    pub prefix_slug: Option<String>,
    pub prefix_color: Option<String>,
    // Phase 2: Reaction info
    pub user_reaction: Option<ReactionType>,
    pub reaction_counts: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PostReaction {
    pub id: Uuid,
    pub post_id: Uuid,
    pub user_id: Uuid,
    pub reaction_type: ReactionType,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ThreadReaction {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub user_id: Uuid,
    pub reaction_type: ReactionType,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub notification_type: String, // 'mention', 'reaction', 'reply', 'solution', 'achievement', 'reply_watched', 'quote'
    pub title: String,
    pub message: Option<String>,
    pub data: Option<serde_json::Value>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationFrequency {
    Instant,
    Digest,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ThreadWatch {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct UserWatch {
    pub id: Uuid,
    pub watcher_id: Uuid,
    pub watched_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Conversation {
    pub id: Uuid,
    pub subject: Option<String>,
    pub is_active: bool,
    pub last_message_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Message {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_id: Uuid,
    pub recipient_id: Uuid,
    pub content: String,
    pub is_read: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Conversation enriquecida con datos del otro participante (para listados de DMs)
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ConversationWithParticipants {
    pub id: Uuid,
    pub subject: Option<String>,
    pub is_active: bool,
    pub last_message_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub user_role: UserRole,
    pub user_is_muted: bool,
    pub other_username: String,
    pub other_avatar_url: Option<String>,
}

/// Message enriquecido con datos del remitente
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct MessageWithSender {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub sender_id: Uuid,
    pub recipient_id: Uuid,
    pub content: String,
    pub is_read: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub sender_username: String,
    pub sender_avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ConversationParticipant {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub user_id: Uuid,
    pub role: UserRole,
    pub is_muted: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Report {
    pub id: Uuid,
    pub reporter_id: Uuid,
    pub target_type: ReportTarget,
    pub thread_id: Uuid,
    pub post_id: Option<Uuid>,
    pub reason: String,
    pub status: ReportStatus,
    pub resolved_by: Option<Uuid>,
    pub resolution_note: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ReportWithContext {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub report: Report,
    pub reporter_username: String,
    pub thread_title: String,
    pub thread_slug: String,
    pub category_slug: String,
    pub post_excerpt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaginatedResponse<T> {
    pub data: Vec<T>,
    pub total: i64,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl<T> PaginatedResponse<T> {
    pub fn new(data: Vec<T>, total: i64, page: u32, per_page: u32) -> Self {
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;
        Self {
            data,
            total,
            page,
            per_page,
            total_pages,
        }
    }
}

// DTOs for requests
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct RegisterRequest {
    #[validate(email(message = "Invalid email format"))]
    pub email: String,
    #[validate(length(min = 3, max = 30, message = "Username must be 3-30 characters"))]
    pub username: String,
    #[validate(length(min = 8, max = 128, message = "Password must be 8-128 characters"))]
    pub password: String,
    #[validate(length(min = 1, max = 50, message = "Display name too long"))]
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct LoginRequest {
    #[validate(email(message = "Invalid email format"))]
    pub email: String,
    pub password: String,
    pub remember_me: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateCategoryRequest {
    #[validate(length(min = 1, max = 50, message = "Name must be 1-50 characters"))]
    pub name: String,
    #[validate(length(min = 1, max = 50, message = "Slug must be 1-50 characters"))]
    pub slug: String,
    #[validate(length(max = 500, message = "Description too long"))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateForumRequest {
    #[validate(length(min = 1, max = 100, message = "Name must be 1-100 characters"))]
    pub name: String,
    #[validate(length(min = 1, max = 100, message = "Slug must be 1-100 characters"))]
    pub slug: String,
    #[validate(length(max = 500, message = "Description too long"))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateCategoryRequest {
    #[validate(length(min = 1, max = 50))]
    pub name: Option<String>,
    #[validate(length(max = 500))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateForumRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    #[validate(length(max = 500))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateUserRequest {
    pub role: Option<UserRole>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateReportRequest {
    pub target_type: ReportTarget,
    pub target_id: Uuid,
    #[validate(length(min = 1, max = 500, message = "El motivo debe tener entre 1 y 500 caracteres"))]
    pub reason: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResolveReportRequest {
    #[validate(length(max = 500, message = "Resolution note too long"))]
    pub resolution_note: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateThreadRequest {
    #[validate(length(min = 1, max = 200, message = "Title must be 1-200 characters"))]
    pub title: String,
    #[validate(length(min = 1, max = 50000, message = "Content too long"))]
    pub content: String,
    pub category_id: Uuid,
    pub forum_id: Option<Uuid>,
    // Phase 1: Optional thread type and prefix
    pub thread_type: Option<ThreadType>,
    pub prefix_id: Option<Uuid>,
    // Phase 1: Poll options (for poll type)
    pub poll_options: Option<Vec<String>>,
    pub poll_closes_at: Option<DateTime<Utc>>,
    pub poll_public_votes: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateThreadRequest {
    #[validate(length(min = 1, max = 200))]
    pub title: Option<String>,
    #[validate(length(min = 1, max = 50000))]
    pub content: Option<String>,
    pub is_pinned: Option<bool>,
    pub is_locked: Option<bool>,
    // Phase 1: Thread type and prefix (only mods/admins can change)
    pub thread_type: Option<ThreadType>,
    pub prefix_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreatePostRequest {
    #[validate(length(min = 1, max = 50000, message = "Content too long"))]
    pub content: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateThreadPrefixRequest {
    #[validate(length(min = 1, max = 30, message = "Name must be 1-30 characters"))]
    pub name: String,
    #[validate(length(min = 1, max = 30, message = "Slug must be 1-30 characters"))]
    pub slug: String,
    #[validate(length(min = 7, max = 7, message = "Color must be 7 characters (hex)"))]
    pub color: String,
    pub is_required: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ThreadPrefixUpdateRequest {
    #[validate(length(min = 1, max = 30))]
    pub name: Option<String>,
    #[validate(length(min = 7, max = 7))]
    pub color: Option<String>,
    pub is_required: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct VotePostRequest {
    pub vote_type: VoteType,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PollVoteRequest {
    pub option_index: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PollResults {
    pub options: Vec<PollOptionResult>,
    pub total_votes: u64,
    pub user_vote: Option<usize>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PollOptionResult {
    pub text: String,
    pub votes: u64,
    pub percentage: f64,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PollOption {
    pub id: Uuid,
    pub text: String,
    pub vote_count: i64,
    pub voted: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VotePollRequest {
    pub option_id: Uuid,
    pub vote_type: VoteType,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ThreadPrefixResponse {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub color: String,
    pub is_required: bool,
    pub sort_order: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PostVoteResponse {
    pub up_votes: i64,
    pub down_votes: i64,
    pub user_vote: Option<VoteType>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PostVoteParams {
    pub post_id: Uuid,
    pub vote_type: VoteType,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct AddReactionRequest {
    pub reaction_type: ReactionType,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct AddThreadReactionRequest {
    pub reaction_type: ReactionType,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReactionCountsResponse {
    pub counts: std::collections::HashMap<String, i64>, // { "like": 5, "love": 3, ... }
    pub user_reaction: Option<ReactionType>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ThreadWatchRequest {
    pub thread_id: Uuid,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UserWatchRequest {
    pub watched_user_id: Uuid,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct MarkNotificationsReadRequest {
    pub notification_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationResponse {
    pub id: Uuid,
    pub notification_type: String,
    pub title: String,
    pub message: Option<String>,
    pub data: Option<serde_json::Value>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationsSummaryResponse {
    pub unread_count: i64,
    pub notifications: Vec<NotificationResponse>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdatePostRequest {
    #[validate(length(min = 1, max = 50000))]
    pub content: Option<String>,
    #[validate(length(max = 500, message = "Edit reason must be at most 500 characters"))]
    pub edit_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PaginationParams {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search_in: Option<String>,
    pub author_username: Option<String>,
    pub tag: Option<String>,
    pub include_replies: Option<bool>,
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            page: Some(1),
            per_page: Some(20),
            search_in: None,
            author_username: None,
            tag: None,
            include_replies: None,
        }
    }
}

impl PaginationParams {
    pub fn page(&self) -> u32 {
        self.page.unwrap_or(1).max(1)
    }
    pub fn per_page(&self) -> u32 {
        self.per_page.unwrap_or(20).clamp(1, 100)
    }
    pub fn offset(&self) -> i64 {
        ((self.page() - 1) * self.per_page()) as i64
    }
    pub fn limit(&self) -> i64 {
        self.per_page() as i64
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NotificationListParams {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub unread_only: Option<bool>,
}

impl Default for NotificationListParams {
    fn default() -> Self {
        Self {
            page: Some(1),
            per_page: Some(20),
            unread_only: Some(false),
        }
    }
}

impl NotificationListParams {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
            ..Default::default()
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminUserListParams {
    pub role: Option<UserRole>,
    pub is_active: Option<bool>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search_in: Option<String>,
    pub author_username: Option<String>,
    pub tag: Option<String>,
    pub include_replies: Option<bool>,
}

impl AdminUserListParams {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "notification_type", rename_all = "snake_case")]
pub enum NotificationType {
    Mention,
    Reaction,
    Reply,
    Solution,
    Achievement,
    WatchThread,
    WatchUser,
}

// Response DTOs
#[derive(Debug, Serialize, ToSchema)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub user: UserProfile,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserProfile {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub role: UserRole,
    pub is_email_verified: bool,
    pub created_at: DateTime<Utc>,
    // Gamification summary
    pub total_xp: i64,
    pub current_level: i32,
    pub streak_days: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminUser {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub role: UserRole,
    pub is_email_verified: bool,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    // Ban/suspension fields
    pub banned_until: Option<DateTime<Utc>>,
    pub ban_reason: Option<String>,
    pub banned_by: Option<Uuid>,
    // Gamification summary
    pub total_xp: i64,
    pub current_level: i32,
    pub streak_days: i32,
}

impl From<User> for AdminUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            username: user.username,
            display_name: user.display_name,
            avatar_url: user.avatar_url,
            bio: user.bio,
            role: user.role,
            is_email_verified: user.is_email_verified,
            is_active: user.is_active,
            created_at: user.created_at,
            banned_until: user.banned_until,
            ban_reason: user.ban_reason,
            banned_by: user.banned_by,
            total_xp: user.total_xp,
            current_level: user.current_level,
            streak_days: user.streak_days,
        }
    }
}

impl From<User> for UserProfile {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            username: user.username,
            display_name: user.display_name,
            avatar_url: user.avatar_url,
            bio: user.bio,
            role: user.role,
            is_email_verified: user.is_email_verified,
            created_at: user.created_at,
            total_xp: user.total_xp,
            current_level: user.current_level,
            streak_days: user.streak_days,
        }
    }
}

/// Moderation action types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "moderation_action", rename_all = "snake_case")]
pub enum ModerationAction {
    UserBan,
    UserUnban,
    UserSuspend,
    UserUnsuspend,
    ThreadLock,
    ThreadUnlock,
    ThreadPin,
    ThreadUnpin,
    ThreadDelete,
    PostDelete,
    PostMarkSolution,
    PostUnmarkSolution,
    ReportResolve,
    ReportDismiss,
    CategoryCreate,
    CategoryUpdate,
    CategoryDelete,
    UserNoteAdd,
    UserNoteUpdate,
    UserNoteDelete,
}

/// Moderation log entry
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ModerationLog {
    pub id: Uuid,
    pub moderator_id: Uuid,
    pub target_user_id: Option<Uuid>,
    pub target_thread_id: Option<Uuid>,
    pub target_post_id: Option<Uuid>,
    pub action: ModerationAction,
    pub reason: Option<String>,
    pub details: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// Moderation log with context for admin views
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ModerationLogWithContext {
    pub id: Uuid,
    pub moderator_id: Uuid,
    pub moderator_username: String,
    pub target_user_id: Option<Uuid>,
    pub target_username: Option<String>,
    pub target_thread_id: Option<Uuid>,
    pub target_thread_title: Option<String>,
    pub target_post_id: Option<Uuid>,
    pub target_post_excerpt: Option<String>,
    pub action: ModerationAction,
    pub reason: Option<String>,
    pub details: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// Moderation log list parameters
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ModerationLogListParams {
    pub moderator_id: Option<Uuid>,
    pub target_user_id: Option<Uuid>,
    pub action: Option<ModerationAction>,
    pub date_from: Option<DateTime<Utc>>,
    pub date_to: Option<DateTime<Utc>>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search_in: Option<String>,
    pub author_username: Option<String>,
    pub tag: Option<String>,
    pub include_replies: Option<bool>,
}

impl ModerationLogListParams {
    pub fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
            ..Default::default()
        }
    }
}

/// User note (moderator note on a user)
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct UserNote {
    pub id: Uuid,
    pub user_id: Uuid,
    pub moderator_id: Uuid,
    pub note: String,
    pub is_private: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// User note with context for admin views
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserNoteWithContext {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub moderator_id: Uuid,
    pub moderator_username: String,
    pub note: String,
    pub is_private: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Create user note request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateUserNoteRequest {
    #[validate(length(min = 1, max = 2000, message = "Note must be 1-2000 characters"))]
    pub note: String,
    pub is_private: Option<bool>,
}

/// Update user note request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateUserNoteRequest {
    #[validate(length(min = 1, max = 2000, message = "Note must be 1-2000 characters"))]
    pub note: Option<String>,
    pub is_private: Option<bool>,
}

/// Ban/suspend user request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct BanUserRequest {
    #[validate(length(min = 1, max = 500, message = "Reason must be 1-500 characters"))]
    pub reason: String,
    pub duration_days: Option<u32>,
    pub permanent: Option<bool>,
}

/// Unban/unsuspend user request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UnbanUserRequest {
    pub reason: Option<String>,
}

/// Request for granting a warning to a user
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct GrantWarningRequest {
    #[validate(length(min = 1, max = 500, message = "Reason must be 1-500 characters"))]
    pub reason: String,
    /// Warning thresholds that trigger level changes [warning_level, count, ...]
    /// Example: ["warning", "3", "muted", "7"] means: after 3 warnings -> warning level, after 7 -> muted
    pub thresholds: Vec<String>,
}

/// Response with warning summary
#[derive(Debug, Serialize, ToSchema)]
pub struct WarningResponse {
    pub user_id: Uuid,
    pub username: String,
    pub warning_level: String,
    pub warning_count: i32,
    pub banned_until: Option<DateTime<Utc>>,
    pub is_banned: bool,
    pub can_post: bool,
}

/// Summary of a single warning
#[derive(Debug, Serialize, ToSchema)]
pub struct UserWarningSummary {
    pub id: Uuid,
    pub level: String,
    pub reason: String,
    pub granted_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub granted_by_username: Option<String>,
}

/// Warning system summary for a user
#[derive(Debug, Serialize, ToSchema)]
pub struct UserWarningSummaryDTO {
    pub user: UserProfile,
    pub warning_level: String,
    pub warning_count: i32,
    pub can_post: bool,
    pub active_warnings: Vec<UserWarningSummary>,
    pub days_until_can_post: Option<i64>,
}

/// Create user note request (for moderation logs)
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateModerationNoteRequest {
    #[validate(length(min = 1, max = 2000, message = "Note must be 1-2000 characters"))]
    pub note: String,
    pub is_private: Option<bool>,
}

/// Update moderation note request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateModerationNoteRequest {
    #[validate(length(min = 1, max = 2000, message = "Note must be 1-2000 characters"))]
    pub note: Option<String>,
    pub is_private: Option<bool>,
}

/// Block relationship between two users
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Block {
    pub id: Uuid,
    pub blocker_id: Uuid,
    pub blocked_id: Uuid,
    pub created_at: DateTime<Utc>,
}

/// Create block request
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateBlockRequest {
    #[validate(length(max = 500, message = "Reason must be at most 500 characters"))]
    pub reason: Option<String>,
}

/// Block status check result
#[derive(Debug, Serialize, ToSchema)]
pub struct BlockStatus {
    pub is_blocked: bool,
    pub blocked_by: Option<String>,
    pub block_created_at: Option<String>,
}

/// Moderation log list params for admin views
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ModerationLogParams {
    pub moderator_id: Option<Uuid>,
    pub target_user_id: Option<Uuid>,
    pub action: Option<ModerationAction>,
    pub date_from: Option<DateTime<Utc>>,
    pub date_to: Option<DateTime<Utc>>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search_in: Option<String>,
    pub author_username: Option<String>,
    pub tag: Option<String>,
    pub include_replies: Option<bool>,
}

/// Moderation statistics
#[derive(Debug, Serialize, ToSchema)]
pub struct ModerationStats {
    pub total_bans: u64,
    pub total_suspensions: u64,
    pub total_reports_resolved: u64,
    pub total_reports_pending: u64,
    pub total_threads_locked: u64,
    pub total_posts_deleted: u64,
    pub actions_today: u64,
    pub actions_this_week: u64,
    pub actions_this_month: u64,
}

/// Detailed gamification profile for a user
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GamificationProfile {
    pub user_id: Uuid,
    pub total_xp: i64,
    pub current_level: i32,
    pub xp_to_next_level: i64,
    pub streak_days: i32,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub gamification_rank: Option<GamificationRankInfo>,
    pub special_ranks: Vec<SpecialRankInfo>,
    pub recent_achievements: Vec<AchievementInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GamificationRankInfo {
    pub name: String,
    pub min_level: i32,
    pub max_level: Option<i32>,
    pub icon: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SpecialRankInfo {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub granted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AchievementInfo {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub tier: i32, // 1=bronze, 2=silver, 3=gold
    pub xp_reward: i64,
    pub unlocked_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CategoryResponse {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
    pub thread_count: i64,
    pub post_count: i64,
    pub last_thread: Option<ThreadSummary>,
    pub forums: Option<Vec<ForumResponse>>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ForumResponse {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub thread_count: i64,
    pub post_count: i64,
    pub last_post_at: Option<DateTime<Utc>>,
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ThreadSummary {
    pub id: Uuid,
    pub title: String,
    pub slug: String,
    pub author_username: String,
    pub reply_count: i64,
    pub last_activity_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ThreadResponse {
    #[serde(flatten)]
    pub thread: ThreadWithDetails,
    pub is_subscribed: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PostResponse {
    #[serde(flatten)]
    pub post: PostWithAuthor,
}

// Claims for JWT
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Claims {
    pub sub: String, // user id
    pub email: String,
    pub username: String,
    pub role: UserRole,
    pub iat: i64,
    pub exp: i64,
    pub iss: String,
    pub aud: String,
    pub token_type: TokenType,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub enum TokenType {
    Access,
    Refresh,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MessageResponse {
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    pub error: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

// Search DTOs
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct SearchThreadsParams {
    #[validate(length(min = 2, max = 200, message = "Query must be 2-200 characters"))]
    pub q: String,
    pub category_id: Option<Uuid>,
    pub author_id: Option<Uuid>,
    pub thread_type: Option<ThreadType>,
    pub prefix_id: Option<Uuid>,
    pub is_solved: Option<bool>,
    pub date_from: Option<chrono::DateTime<chrono::Utc>>,
    pub date_to: Option<chrono::DateTime<chrono::Utc>>,
    pub sort: Option<SearchSort>,
    pub sort_dir: Option<SortDirection>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search_in: Option<String>,
    pub author_username: Option<String>,
    pub tag: Option<String>,
    pub include_replies: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum SearchSort {
    #[default]
    Relevance,
    CreatedAt,
    LastActivityAt,
    ViewCount,
    ReplyCount,
    VoteCount,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum SortDirection {
    Asc,
    #[default]
    Desc,
}



#[derive(Debug, Serialize, ToSchema)]
pub struct SearchResult {
    pub threads: PaginatedResponse<ThreadWithDetails>,
    pub users: Vec<UserProfile>,
    pub categories: Vec<Category>,
}

// Search suggestions
#[derive(Debug, Serialize, ToSchema)]
pub struct SearchSuggestion {
    pub text: String,
    pub suggestion_type: SuggestionType,
    pub count: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionType {
    Query,
    Tag,
    Author,
    Category,
}

// Search suggestion response
#[derive(Debug, Serialize, ToSchema)]
pub struct SearchSuggestionsResponse {
    pub suggestions: Vec<SearchSuggestion>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct SearchSuggestionsParams {
    #[validate(length(min = 2, max = 200, message = "Query must be 2-200 characters"))]
    pub q: String,
    pub limit: Option<u32>,
}

// Resource types (XenForo-style Resource Manager)
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceCategory {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub resource_count: i64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceCategoryWithStats {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub resource_count: i64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Resource {
    pub id: Uuid,
    pub category_id: Uuid,
    pub author_id: Uuid,
    pub title: String,
    pub slug: String,
    pub description: String,
    pub external_url: String,
    pub version: Option<String>,
    pub version_string: Option<String>,
    pub download_count: i64,
    pub view_count: i64,
    pub rating: f64,
    pub review_count: i64,
    pub is_featured: bool,
    pub is_active: bool,
    pub category_color: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceWithDetails {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub resource: Resource,
    pub category_name: String,
    pub category_slug: String,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_avatar_url: Option<String>,
    pub author_role: UserRole,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub tags: Vec<ResourceTag>,
    pub versions: Vec<ResourceVersion>,
    pub reviews: Vec<ResourceReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceVersion {
    pub id: Uuid,
    pub resource_id: Uuid,
    pub version_string: String,
    pub changelog: Option<String>,
    pub file_url: Option<String>,
    pub file_size: Option<i64>,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceReview {
    pub id: Uuid,
    pub resource_id: Uuid,
    pub author_id: Uuid,
    pub rating: i32,
    pub title: String,
    pub content: String,
    pub is_approved: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub author_username: String,
    pub author_avatar_url: Option<String>,
    pub author_display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ResourceTag {
    pub id: Uuid,
    pub resource_id: Uuid,
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResourceTagRequest {
    #[validate(length(min = 1, max = 50))]
    pub name: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResourceVersionRequest {
    #[validate(length(min = 1, max = 50))]
    pub version_string: String,
    #[validate(length(max = 2000))]
    pub changelog: Option<String>,
    pub file_url: Option<String>,
    pub file_size: Option<i64>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResourceReviewRequest {
    #[validate(range(min = 1, max = 5))]
    pub rating: i32,
    #[validate(length(min = 1, max = 100))]
    pub title: String,
    #[validate(length(min = 1, max = 2000))]
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
pub struct CreateResourceCategoryRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    #[validate(length(min = 1, max = 100))]
    pub slug: String,
    #[validate(length(max = 500))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
    pub category_id: Uuid,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateResourceCategoryRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    #[validate(length(max = 500))]
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Validate, ToSchema)]
pub struct CreateResourceRequest {
    #[validate(length(min = 1, max = 200))]
    pub title: String,
    #[validate(length(min = 1, max = 250))]
    pub slug: String,
    #[validate(length(min = 1, max = 5000))]
    pub description: String,
    #[validate(length(min = 1, max = 500))]
    pub external_url: String,
    pub category_id: Uuid,
    pub forum_id: Option<Uuid>,
    pub thread_type: Option<ThreadType>,
    pub prefix_id: Option<Uuid>,
    pub poll_options: Option<Vec<String>>,
    pub poll_closes_at: Option<DateTime<Utc>>,
    pub poll_public_votes: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub version: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateResourceRequest {
    #[validate(length(min = 1, max = 200))]
    pub title: Option<String>,
    #[validate(length(min = 1, max = 5000))]
    pub description: Option<String>,
    pub external_url: Option<String>,
    pub version: Option<String>,
    pub prefix_id: Option<Uuid>,
    pub is_pinned: Option<bool>,
    pub is_locked: Option<bool>,
    pub is_featured: Option<bool>,
    pub is_active: Option<bool>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize, Validate, ToSchema)]
pub struct ResourceListParams {
    pub category_id: Option<Uuid>,
    pub forum_id: Option<Uuid>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub sort: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ResourceCategoryListParams {
    pub include_inactive: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_rol_se_serializa_en_minusculas() {
        assert_eq!(
            serde_json::to_string(&UserRole::Moderator).unwrap(),
            "\"moderator\""
        );
        assert_eq!(
            serde_json::to_string(&UserRole::Admin).unwrap(),
            "\"admin\""
        );
    }

    #[test]
    fn los_detalles_del_hilo_y_la_respuesta_se_aplanan() {
        let now = Utc::now();
        let thread = ThreadWithDetails {
            thread: Thread {
                id: Uuid::new_v4(),
                category_id: Uuid::new_v4(),
                forum_id: None,
                author_id: Uuid::new_v4(),
                title: "Hola".to_string(),
                slug: "hola".to_string(),
                content: "Cuerpo".to_string(),
                is_pinned: false,
                is_locked: false,
                view_count: 0,
                reply_count: 0,
                last_activity_at: now,
                created_at: now,
                updated_at: now,
                thread_type: ThreadType::Discussion,
                prefix_id: None,
                solution_post_id: None,
                poll_options: None,
                poll_closes_at: None,
                poll_public_votes: false,
            },
            category_name: "General".to_string(),
            category_slug: "general".to_string(),
            author_username: "pato".to_string(),
            author_display_name: None,
            author_avatar_url: None,
            prefix_name: None,
            prefix_slug: None,
            prefix_color: None,
            // Phase 2: Reaction info
            user_reaction: None,
            reaction_counts: None,
        };

        let json = serde_json::to_value(&thread).unwrap();
        assert_eq!(json["title"], "Hola");
        assert_eq!(json["category_slug"], "general");
        assert!(json.get("thread").is_none());

        let post = PostWithAuthor {
            post: Post {
                id: Uuid::new_v4(),
                thread_id: thread.thread.id,
                author_id: thread.thread.author_id,
                content: "Respuesta".to_string(),
                is_solution: false,
                created_at: now,
                updated_at: now,
                up_votes: 0,
                down_votes: 0,
            },
            author_username: "pato".to_string(),
            author_display_name: None,
            author_avatar_url: None,
            author_role: UserRole::User,
            user_vote: None,
            user_reaction: None,
            reaction_counts: None,
        };

        let json = serde_json::to_value(&post).unwrap();
        assert_eq!(json["content"], "Respuesta");
        assert_eq!(json["author_role"], "user");
        assert!(json.get("post").is_none());
    }

    fn usuario_de_prueba() -> User {
        let now = Utc::now();
        User {
            id: Uuid::new_v4(),
            email: "qa@example.com".to_string(),
            username: "qa".to_string(),
            password_hash: "hash".to_string(),
            display_name: None,
            avatar_url: None,
            bio: None,
            role: UserRole::Admin,
            is_email_verified: true,
            is_active: false,
            last_login_at: None,
            created_at: now,
            updated_at: now,
            banned_until: None,
            ban_reason: None,
            banned_by: None,
            total_xp: 0,
            current_level: 1,
            streak_days: 0,
            last_activity_at: None,            streak_frozen: Some(false),            karma: 0,            warning_level: "active".to_string(),            warning_count: 0,            is_online: false,            last_seen_at: None,
        }
    }

    #[test]
    fn un_motivo_de_reporte_vacio_o_mayor_a_500_caracteres_se_rechaza() {
        let objetivo = Uuid::new_v4();
        for motivo in ["", &"x".repeat(501)] {
            let req = CreateReportRequest {
                target_type: ReportTarget::Thread,
                target_id: objetivo,
                reason: motivo.to_string(),
            };
            assert!(req.validate().is_err(), "motivo rechazado: {motivo:?}");
        }

        let valido = CreateReportRequest {
            target_type: ReportTarget::Thread,
            target_id: objetivo,
            reason: "x".repeat(500),
        };
        assert!(valido.validate().is_ok());
    }

    #[test]
    fn una_nota_de_resolucion_mayor_a_500_caracteres_se_rechaza() {
        assert!(ResolveReportRequest {
            resolution_note: Some("x".repeat(500)),
        }
        .validate()
        .is_ok());
        assert!(ResolveReportRequest {
            resolution_note: Some("x".repeat(501)),
        }
        .validate()
        .is_err());
        assert!(ResolveReportRequest {
            resolution_note: None,
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn el_perfil_publico_no_revela_el_estado_activo_y_el_admin_si() {
        let user = usuario_de_prueba();
        let publico = serde_json::to_value(UserProfile::from(user.clone())).unwrap();
        let admin = serde_json::to_value(AdminUser::from(user)).unwrap();

        assert!(publico.get("is_active").is_none());
        assert_eq!(admin["is_active"], false);
        assert_eq!(admin["role"], "admin");
    }

    #[test]
    fn los_reportes_usan_minusculas_y_se_aplanan() {
        assert_eq!(
            serde_json::to_string(&ReportTarget::Thread).unwrap(),
            "\"thread\""
        );
        assert_eq!(
            serde_json::to_string(&ReportTarget::Post).unwrap(),
            "\"post\""
        );
        assert_eq!(
            serde_json::from_str::<ReportStatus>("\"resolved\"").unwrap(),
            ReportStatus::Resolved
        );

        let now = Utc::now();
        let report = ReportWithContext {
            report: Report {
                id: Uuid::new_v4(),
                reporter_id: Uuid::new_v4(),
                target_type: ReportTarget::Post,
                thread_id: Uuid::new_v4(),
                post_id: Some(Uuid::new_v4()),
                reason: "Spam".to_string(),
                status: ReportStatus::Pending,
                resolved_by: None,
                resolution_note: None,
                resolved_at: None,
                created_at: now,
                updated_at: now,
            },
            reporter_username: "pato".to_string(),
            thread_title: "Hola".to_string(),
            thread_slug: "hola".to_string(),
            category_slug: "general".to_string(),
            post_excerpt: None,
        };

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["target_type"], "post");
        assert_eq!(json["thread_slug"], "hola");
        assert!(json.get("report").is_none());
    }
}
