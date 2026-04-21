const API_BASE = 'http://localhost:3001/api';

function getToken(): string | null {
  return localStorage.getItem('signalhouse_token');
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(options.headers as Record<string, string> || {}),
  };
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const res = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers,
  });

  if (!res.ok) {
    throw new Error(`API error: ${res.status} ${res.statusText}`);
  }

  if (res.status === 204 || res.headers.get('content-length') === '0') {
    return {} as T;
  }

  return res.json();
}

export const api = {
  // Auth
  login: (linkedin_id: string) =>
    request('/auth/login', { method: 'POST', body: JSON.stringify({ linkedin_id }) }),
  signup: (data: Record<string, unknown>) =>
    request('/auth/signup', { method: 'POST', body: JSON.stringify(data) }),
  me: () => request('/auth/me'),
  signNda: () => request('/auth/sign-nda', { method: 'POST' }),

  // Rooms
  getRooms: () => request('/rooms'),
  getRoom: (slug: string) => request(`/rooms/${slug}`),

  // Threads
  getThreads: (slug: string) => request(`/rooms/${slug}/threads`),
  getThread: (id: string) => request(`/threads/${id}`),
  createThread: (slug: string, data: { title: string; content: string; image_url?: string }) =>
    request(`/rooms/${slug}/threads/new`, { method: 'POST', body: JSON.stringify(data) }),
  deleteThread: (id: string) => request(`/threads/${id}`, { method: 'DELETE' }),

  // Posts
  getPosts: (threadId: string) => request(`/threads/${threadId}/posts`),
  createPost: (threadId: string, data: { content: string; image_url?: string }) =>
    request(`/threads/${threadId}/posts`, { method: 'POST', body: JSON.stringify(data) }),
  createFeedback: (postId: string, vote_type: number) =>
    request(`/posts/${postId}/feedback`, { method: 'POST', body: JSON.stringify({ vote_type }) }),
  changedMind: (postId: string) => request(`/posts/${postId}/changed_mind`, { method: 'POST' }),
  deletePost: (postId: string) => request(`/posts/${postId}`, { method: 'DELETE' }),

  // Users
  getUsers: () => request('/users'),
  getUser: (id: string) => request(`/users/${id}`),
  updateProfile: (data: Record<string, unknown>) =>
    request('/users/me/profile', { method: 'PUT', body: JSON.stringify(data) }),
  adminListUsers: () => request('/admin/users'),
  adminSuspendUser: (id: string) => request(`/admin/users/${id}/suspend`, { method: 'PUT' }),
  adminRestoreUser: (id: string) => request(`/admin/users/${id}/restore`, { method: 'PUT' }),

  // Invites
  validateInvite: (code: string) => request(`/invites/${code}`),
  generateInvite: () => request('/invites', { method: 'POST' }),
  myInvites: () => request('/my-invites'),

  // DMs
  getConversations: () => request('/dm'),
  getMessages: (userId: string) => request(`/dm/${userId}`),
  sendMessage: (userId: string, content: string) =>
    request(`/dm/${userId}/send`, { method: 'POST', body: JSON.stringify({ content }) }),

  // Flags
  flagUser: (target_id: string, reason: string, detail?: string) =>
    request('/flags', { method: 'POST', body: JSON.stringify({ target_id, reason, detail }) }),
};
