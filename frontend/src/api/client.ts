import type {
  Room,
  Thread,
  Post,
  PostWithAuthor,
  ThreadWithAuthor,
  User,
  PublicUser,
  Invitation,
  DmConversation,
  DirectMessage,
  CommonsThread,
  SocialBreakdown,
  InviteResponse,
  SignupRequest,
  UpdateProfileRequest,
  ApiToken,
  CreateTokenResponse,
  TokenScope,
  WhoamiResponse,
  UsageResponse,
  VaultNdaTextResponse,
  VaultNdaStatusResponse,
  VaultFilterMode,
  PublicSettings,
  AdminSettingRow,
  RealtimeEvent,
  PendingPasswordReset,
  RoomPetition,
} from '../types';
import type { ApiSchema } from './generated';

const API_BASE = (import.meta.env.VITE_API_URL as string | undefined) ?? 'http://localhost:3001/api';

// Auth now lives in an httpOnly `signalhouse_session` cookie set by the backend.
// We no longer touch localStorage for the token — it was XSS-vulnerable. The cookie
// is forwarded automatically via `credentials: 'include'`.

/**
 * `request` is the only place we touch fetch. It centralises:
 *   - JSON encoding/decoding (including the 204/empty-body case)
 *   - Authorization header injection
 *   - Error normalisation: throws an `ApiError` carrying status + body for callers who care
 */
export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(status: number, statusText: string, body: unknown) {
    super(`API error: ${status} ${statusText}`);
    this.status = status;
    this.body = body;
    this.name = 'ApiError';
  }
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...((options.headers as Record<string, string> | undefined) ?? {}),
  };

  const res = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers,
    // Send + accept the httpOnly session cookie cross-origin. Required because
    // the dev frontend (:5173) and backend (:3001) live on different ports.
    credentials: 'include',
  });

  if (!res.ok) {
    let body: unknown = undefined;
    try {
      body = await res.text();
    } catch {
      /* ignore */
    }
    throw new ApiError(res.status, res.statusText, body);
  }

  if (res.status === 204 || res.headers.get('content-length') === '0') {
    return {} as T;
  }
  return res.json() as Promise<T>;
}

async function requestDownload(path: string, options: RequestInit = {}): Promise<void> {
  const res = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers: {
      ...((options.headers as Record<string, string> | undefined) ?? {}),
    },
    credentials: 'include',
  });

  if (!res.ok) {
    let body: unknown = undefined;
    try {
      body = await res.text();
    } catch {
      /* ignore */
    }
    throw new ApiError(res.status, res.statusText, body);
  }

  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const disposition = res.headers.get('content-disposition') ?? '';
  const filename = disposition.match(/filename="?([^";]+)"?/i)?.[1] ?? 'signal-house-export.md';
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}

// Pagination helpers — kept as objects so callers can pass ?{ page, limit } without
// caring about query-string encoding details.
export interface Page {
  page?: number;
  limit?: number;
}
export type MemberSort = 'newest' | 'reputation' | 'name';

export interface UserListQuery extends Page {
  q?: string;
  include_synthetic?: boolean;
  sort?: MemberSort;
}

export interface ThreadListQuery extends Page {
  vault_filter?: VaultFilterMode;
  before?: string;
}

export interface CommonsQuery {
  limit?: number;
  before?: string;
  vault_filter?: VaultFilterMode;
}
export interface MessageListQuery {
  before?: string;
  limit?: number;
}

function qs(params?: Record<string, unknown>): string {
  if (!params) return '';
  const usp = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v === undefined || v === null || v === '') continue;
    usp.set(k, String(v));
  }
  const s = usp.toString();
  return s ? `?${s}` : '';
}

// Cast helper: tells TS that our typed query objects are also valid as a generic
// string-keyed record for the purpose of URL encoding. The runtime is fine; the
// types are just being narrow.
const asRec = (p: object | undefined): Record<string, unknown> | undefined =>
  p as Record<string, unknown> | undefined;

export const api = {
  // Auth — username + password now (no more mock LinkedIn-id login).
  login: (username: string, password: string) =>
    request<ApiSchema<'AuthResponse'>>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ username, password }),
    }),
  signup: (data: SignupRequest) =>
    request<ApiSchema<'AuthResponse'>>('/auth/signup', {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  exportMyData: () => request<unknown>('/users/me/export'),
  deleteMyAccount: () => request<void>('/users/me', { method: 'DELETE' }),
  adminResetPassword: (id: string, new_password: string) =>
    request<void>(`/admin/users/${id}/reset-password`, {
      method: 'PUT',
      body: JSON.stringify({ new_password }),
    }),
  me: () => request<User>('/auth/me'),
  logout: () => request<void>('/auth/logout', { method: 'POST' }),
  changePassword: (current_password: string, new_password: string) =>
    request<ApiSchema<'AuthResponse'>>('/auth/change-password', {
      method: 'PUT',
      body: JSON.stringify({ current_password, new_password }),
    }),
  signNda: () => request<void>('/auth/sign-nda', { method: 'POST' }),

  // Password reset (out-of-band via LinkedIn DM — no email).
  requestPasswordReset: (username: string) =>
    request<void>('/auth/request-password-reset', {
      method: 'POST',
      body: JSON.stringify({ username }),
    }),
  resetPassword: (username: string, code: string, new_password: string) =>
    request<void>('/auth/reset-password', {
      method: 'POST',
      body: JSON.stringify({ username, code, new_password }),
    }),
  adminListPasswordResetRequests: () =>
    request<PendingPasswordReset[]>('/admin/password-reset-requests'),
  adminApprovePasswordReset: (id: string) =>
    request<{ code: string; expires_at: string }>(
      `/admin/password-reset-requests/${id}/approve`,
      { method: 'POST' },
    ),
  adminRejectPasswordReset: (id: string) =>
    request<void>(`/admin/password-reset-requests/${id}/reject`, { method: 'POST' }),

  // Rooms
  getCommons: (params?: CommonsQuery) =>
    request<CommonsThread[]>(`/commons${qs(asRec(params))}`),
  getRooms: () => request<Room[]>('/rooms'),
  getRoom: (slug: string) => request<Room>(`/rooms/${slug}`),

  // Threads
  getThreads: (slug: string, params?: ThreadListQuery) =>
    request<ThreadWithAuthor[]>(`/rooms/${slug}/threads${qs(asRec(params))}`),
  getThread: (id: string) => request<ThreadWithAuthor>(`/threads/${id}`),
  createThread: (slug: string, data: { title: string; content: string; image_url?: string; is_vault_only?: boolean }) =>
    request<Thread>(`/rooms/${slug}/threads/new`, {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  deleteThread: (id: string) => request<void>(`/threads/${id}`, { method: 'DELETE' }),
  exportThread: (id: string) => requestDownload(`/threads/${id}/export`, { method: 'POST' }),
  completeThread: (id: string) => request<Thread>(`/threads/${id}/complete`, { method: 'POST' }),

  // Posts
  getPosts: (threadId: string, params?: Page) =>
    request<PostWithAuthor[]>(`/threads/${threadId}/posts${qs(asRec(params))}`),
  createPost: (threadId: string, data: { content: string; image_url?: string }) =>
    request<Post>(`/threads/${threadId}/posts`, {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  createFeedback: (postId: string, vote_type: number) =>
    request<void>(`/posts/${postId}/feedback`, {
      method: 'POST',
      body: JSON.stringify({ vote_type }),
    }),
  changedMind: (postId: string) =>
    request<void>(`/posts/${postId}/changed_mind`, { method: 'POST' }),
  deletePost: (postId: string) =>
    request<void>(`/posts/${postId}`, { method: 'DELETE' }),

  // Users
  getUsers: (params?: UserListQuery) =>
    request<PublicUser[]>(`/users${qs(asRec(params))}`),
  getUser: (id: string) => request<PublicUser>(`/users/${id}`),
  getSocialBreakdown: () => request<SocialBreakdown>('/users/me/social-breakdown'),
  updateProfile: (data: UpdateProfileRequest) =>
    request<PublicUser>('/users/me/profile', {
      method: 'PUT',
      body: JSON.stringify(data),
    }),
  adminListUsers: (params?: Page) =>
    request<User[]>(`/admin/users${qs(asRec(params))}`),
  adminSuspendUser: (id: string) =>
    request<void>(`/admin/users/${id}/suspend`, { method: 'PUT' }),
  adminRestoreUser: (id: string) =>
    request<void>(`/admin/users/${id}/restore`, { method: 'PUT' }),

  // Invites
  validateInvite: (code: string) => request<Invitation>(`/invites/${code}`),
  generateInvite: () => request<InviteResponse>('/invites', { method: 'POST' }),
  deleteInvite: (id: string) => request<void>(`/invites/${id}`, { method: 'DELETE' }),
  myInvites: () => request<Invitation[]>('/my-invites'),

  // Room Petitions
  getRoomPetitions: () => request<RoomPetition[]>('/room-petitions'),
  createRoomPetition: (data: { name: string; slug: string; description: string; icon?: string }) =>
    request<RoomPetition>('/room-petitions', { method: 'POST', body: JSON.stringify(data) }),
  voteRoomPetition: (id: string) =>
    request<void>(`/room-petitions/${id}/vote`, { method: 'POST' }),
  adminApproveRoomPetition: (id: string) =>
    request<void>(`/admin/room-petitions/${id}/approve`, { method: 'POST' }),
  adminRejectRoomPetition: (id: string) =>
    request<void>(`/admin/room-petitions/${id}/reject`, { method: 'POST' }),

  // DMs
  getConversations: () => request<DmConversation[]>('/dm'),
  getMessages: (userId: string, params?: MessageListQuery) =>
    request<DirectMessage[]>(`/dm/${userId}${qs(asRec(params))}`),
  sendMessage: (userId: string, content: string) =>
    request<DirectMessage>(`/dm/${userId}/send`, {
      method: 'POST',
      body: JSON.stringify({ content }),
    }),

  // Flags
  flagUser: (target_id: string, reason: string, detail?: string) =>
    request<void>('/flags', {
      method: 'POST',
      body: JSON.stringify({ target_id, reason, detail }),
    }),

  // Feedback
  submitFeedback: (content: string) =>
    request<void>('/feedback', {
      method: 'POST',
      body: JSON.stringify({ content }),
    }),

  // API tokens (for agents)
  listTokens: () => request<ApiToken[]>('/tokens'),
  createToken: (data: { name: string; scopes: TokenScope[]; expires_in_days?: number }) =>
    request<CreateTokenResponse>('/tokens', {
      method: 'POST',
      body: JSON.stringify(data),
    }),
  revokeToken: (id: string) => request<void>(`/tokens/${id}`, { method: 'DELETE' }),
  tokenUsage: (id: string, hours = 24) =>
    request<UsageResponse>(`/tokens/${id}/usage?hours=${hours}`),
  whoami: () => request<WhoamiResponse>('/agent/whoami'),

  // ── Vault NDA ──────────────────────────────────────────────────────────────
  vaultNdaText: () => request<VaultNdaTextResponse>('/vault-nda/text'),
  vaultNdaStatus: () => request<VaultNdaStatusResponse>('/vault-nda/me'),
  signVaultNda: (signature_name: string, acknowledged_text_hash: string) =>
    request<{ signature: { id: string; signed_at: string }; vault_access: boolean }>('/vault-nda/sign', {
      method: 'POST',
      body: JSON.stringify({ signature_name, acknowledged_text_hash }),
    }),
  /** Absolute URL for the printable document — use in an anchor, not a fetch. */
  vaultNdaMyDocumentUrl: () => `${API_BASE}/vault-nda/me/document.html`,
  vaultNdaOthersDocumentUrl: (userId: string) =>
    `${API_BASE}/vault-nda/signatures/${userId}/document.html`,

  // ── Runtime app settings ──────────────────────────────────────────────────
  publicSettings: () => request<PublicSettings>('/settings/public'),
  adminSettings: () => request<AdminSettingRow[]>('/admin/settings'),
  adminUpdateSetting: (key: string, value: unknown) =>
    request<void>(`/admin/settings/${encodeURIComponent(key)}`, {
      method: 'PUT',
      body: JSON.stringify({ value }),
    }),
};

/** Public URL for the OpenAPI spec — same-origin so MCP servers can fetch it. */
export const OPENAPI_URL = `${API_BASE}/openapi.json`;

export function connectEvents(onEvent: (event: RealtimeEvent) => void): () => void {
  const source = new EventSource(`${API_BASE}/events`, { withCredentials: true });
  const eventNames = ['dm.message', 'thread.reply', 'moderation.flag', 'sync.required'];

  const handle = (kind: string) => (message: MessageEvent) => {
    try {
      const parsed = JSON.parse(message.data) as Partial<RealtimeEvent>;
      onEvent({
        id: parsed.id ?? message.lastEventId ?? `${kind}:${Date.now()}`,
        user_id: parsed.user_id ?? '',
        kind: parsed.kind ?? kind,
        payload: (parsed.payload ?? parsed) as Record<string, unknown>,
        created_at: parsed.created_at ?? new Date().toISOString(),
      });
    } catch {
      onEvent({
        id: message.lastEventId ?? `${kind}:${Date.now()}`,
        user_id: '',
        kind,
        payload: { raw: message.data },
        created_at: new Date().toISOString(),
      });
    }
  };

  const handlers = eventNames.map((name) => {
    const handler = handle(name);
    source.addEventListener(name, handler);
    return { name, handler };
  });

  return () => {
    for (const { name, handler } of handlers) {
      source.removeEventListener(name, handler);
    }
    source.close();
  };
}
