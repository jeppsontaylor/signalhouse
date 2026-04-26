export interface User {
  id: string;
  linkedin_id?: string | null;
  linkedin_url?: string | null;
  full_name?: string;
  display_name: string;
  anonymous_name?: string | null;
  is_anonymous?: boolean;
  is_synthetic?: boolean;
  avatar_url?: string | null;
  title?: string | null;
  company?: string | null;
  city?: string | null;
  bio?: string | null;
  role?: string;
  status?: string;
  dm_permission?: string;
  invite_count?: number;
  max_invites?: number;
  nda_signed_at?: string | null;
  reputation_score?: number;
  created_at?: string | null;
}

/** Server-side projection of a user that's safe to share with other members. */
export type PublicUser = User;

export interface Room {
  id: string;
  name: string;
  slug: string;
  description?: string;
  icon?: string;
  is_private: boolean;
  sort_order: number;
  access_level: string;
}

export interface RoomPetition {
  id: string;
  petitioner_id: string;
  name: string;
  slug: string;
  description: string;
  icon?: string;
  status: string;
  vote_count: number;
  created_at: string;
  has_voted: boolean;
}

export interface Thread {
  id: string;
  room_id: string;
  author_id: string;
  title: string;
  pinned: boolean;
  reply_count: number;
  last_activity_at?: string;
  created_at?: string;
  status?: string;
  git_export_path?: string;
  author?: User;
  /** Non-null when an API token created this thread. */
  posted_via_token_id?: string | null;
  /** True for Vault-only threads. Present only when the caller has signed the Vault NDA. */
  is_vault_only?: boolean;
}

export interface ThreadWithAuthor extends Thread {
  author: PublicUser;
}

export interface Post {
  id: string;
  thread_id: string;
  author_id: string;
  content: string;
  image_url?: string;
  upvote_count?: number;
  downvote_count?: number;
  changed_my_mind_count?: number;
  user_vote?: number;
  created_at?: string;
  author?: User;
  /** Non-null when an API token was used to post this — render an agent badge. */
  posted_via_token_id?: string | null;
}

export interface PostWithAuthor extends Post {
  author: PublicUser;
}

export interface Invitation {
  id: string;
  inviter_id: string | null;
  code: string;
  status: string;
  claimed_by?: string;
  created_at?: string;
  claimed_at?: string;
}

export interface InviteResponse {
  code: string;
  url: string;
}

export interface DirectMessage {
  id: string;
  sender_id: string;
  recipient_id: string;
  content: string;
  read_at?: string;
  created_at?: string;
  posted_via_token_id?: string | null;
}

export type TokenScope = 'read' | 'write' | 'admin';

export interface ApiToken {
  id: string;
  name: string;
  token_prefix: string;
  scopes: TokenScope[];
  expires_at?: string | null;
  last_used_at?: string | null;
  revoked_at?: string | null;
  created_at?: string | null;
}

export interface CreateTokenResponse extends ApiToken {
  /** Plaintext token, returned exactly once at creation. Format: shp_xxx... */
  token: string;
}

export interface UsageBucket {
  hour: string;
  endpoint: string;
  count: number;
  last_seen: string;
}

export interface UsageResponse {
  token_id: string;
  hours: number;
  buckets: UsageBucket[];
}

// ── Vault NDA ─────────────────────────────────────────────────────────────────────

export interface VaultNdaTextResponse {
  version: string;
  hash: string;
  text: string;
  legal_review_notice: string;
}

export interface VaultNdaSignatureView {
  id: string;
  user_id: string;
  nda_version: string;
  signed_text_hash: string;
  signature_name: string;
  signed_at: string;
}

export interface VaultNdaStatusResponse {
  current_version: string;
  current_hash: string;
  signed: boolean;
  signature: VaultNdaSignatureView | null;
  /** true iff signed AND the signed version matches the current version. */
  vault_access: boolean;
}

export type VaultFilterMode = 'all' | 'public' | 'vault_only';

// ── Runtime app settings ──────────────────────────────────────────────────────────

export interface PublicSettings {
  /** When false, synthetic accounts are hidden from every list endpoint and the UI
   *  doesn't render the synthetic badge (it would have nothing to label). */
  synthetic_visible: boolean;
}

export interface AdminSettingRow {
  key: string;
  value: unknown;
  updated_at: string;
  updated_by?: string | null;
}

export interface WhoamiResponse {
  user_id: string;
  display_name: string;
  linkedin_id?: string | null;
  is_agent: boolean;
  token_id?: string | null;
  token_name?: string | null;
  scopes: TokenScope[];
  rate_limit: {
    note: string;
    reads_per_min: number;
    writes_per_min: number;
  };
}

export interface DmConversation {
  user: User;
  last_message: DirectMessage;
  unread_count: number;
}

export interface CommonsThread extends Omit<Thread, 'author'> {
  room_name: string;
  room_slug: string;
  author: {
    display_name: string;
    avatar_url?: string | null;
    /** True iff the author is a synthetic test account — render the FAKE badge. */
    is_synthetic?: boolean;
  };
}

export interface AuthResponse {
  user: User;
}

export interface RealtimeEvent<TPayload = Record<string, unknown>> {
  id: string;
  user_id: string;
  kind: string;
  payload: TPayload;
  created_at: string;
}

export interface SignupRequest {
  invite_code: string;
  /** User-chosen username; stored server-side in the `linkedin_id` column. */
  username: string;
  /** Plaintext password. Min 8 / max 128 chars server-side. Hashed server-side with argon2id. */
  password: string;
  full_name: string;
  display_name?: string;
  /** Optional profile decoration; no ownership proof. */
  linkedin_url?: string;
  title?: string;
  company?: string;
  city?: string;
  bio?: string;
}

export interface UpdateProfileRequest {
  display_name?: string;
  anonymous_name?: string;
  is_anonymous?: boolean;
  title?: string;
  company?: string;
  city?: string;
  bio?: string;
  dm_permission?: string;
  avatar_url?: string;
}

export interface SocialBreakdown {
  total_score: number;
  content_points: number;
  network_points: number;
  code_points: number;
}

export interface PendingPasswordReset {
  id: string;
  user_id: string;
  username: string;
  display_name: string;
  linkedin_url: string | null;
  requested_at: string;
  status: string;
}
