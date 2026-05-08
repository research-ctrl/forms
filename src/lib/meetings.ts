import { supabase, supabaseConfigured } from "./supabase";
import type { Meeting } from "../types/meeting";

export async function listMeetings(): Promise<Meeting[]> {
  if (!supabaseConfigured) return [];
  const { data, error } = await supabase
    .from("meetings")
    .select("*")
    .order("started_at", { ascending: false });
  if (error) throw error;
  return (data ?? []) as Meeting[];
}

export async function getMeeting(id: string): Promise<Meeting | null> {
  if (!supabaseConfigured) return null;
  const { data, error } = await supabase
    .from("meetings")
    .select("*")
    .eq("id", id)
    .maybeSingle();
  if (error) throw error;
  return (data as Meeting) ?? null;
}

export async function createMeeting(
  userId: string,
  title?: string,
): Promise<Meeting> {
  const { data, error } = await supabase
    .from("meetings")
    .insert({ user_id: userId, title: title ?? null })
    .select()
    .single();
  if (error) throw error;
  return data as Meeting;
}

export async function endMeeting(
  id: string,
  patch: { transcript?: string; summary?: string },
): Promise<Meeting> {
  const { data, error } = await supabase
    .from("meetings")
    .update({
      ended_at: new Date().toISOString(),
      transcript: patch.transcript,
      summary: patch.summary,
    })
    .eq("id", id)
    .select()
    .single();
  if (error) throw error;
  return data as Meeting;
}
