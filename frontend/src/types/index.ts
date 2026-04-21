export interface User {
  id: string;
  linkedin_id?: string;
  linkedin_url?: string;
  full_name?: string;
  display_name: string;
  anonymous_name?: string;
  is_anonymous?: boolean;
  avatar_url?: string;
  title?: string;
  company?: string;
  city?: string;
  bio?: string;
  role?: string;
  status?: string;
  dm_permission?: string;
  invite_count?: number;
  max_invites?: number;
  nda_signed_at?: string;
  reputation_score?: number;
  created_at?: string;
}

export interface Room {
  id: string;
  name: string;
  slug: string;
  description?: string;
  icon?: string;
  is_private: boolean;
  sort_order: number;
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
  author?: User;
}

export interface Post {
  id: string;
  thread_id: string;
  author_id: string;
  content: string;
  image_url?: string;
  upvote_count?: number;
  downvote_count?: number;
  user_vote?: number;
  created_at?: string;
  author?: User;
}

export interface Invitation {
  id: string;
  inviter_id: string;
  code: string;
  status: string;
  claimed_by?: string;
  created_at?: string;
  claimed_at?: string;
}

export interface DirectMessage {
  id: string;
  sender_id: string;
  recipient_id: string;
  content: string;
  read_at?: string;
  created_at?: string;
}

export interface DmConversation {
  user: User;
  last_message: DirectMessage;
  unread_count: number;
}
