export interface Meeting {
  id: string;
  user_id: string;
  title: string | null;
  started_at: string;
  ended_at: string | null;
  audio_r2_key: string | null;
  transcript: string | null;
  summary: string | null;
  created_at: string;
}
