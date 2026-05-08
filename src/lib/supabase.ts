import { createClient, type SupabaseClient } from "@supabase/supabase-js";

declare global {
  interface ImportMetaEnv {
    VITE_SUPABASE_URL?: string;
    VITE_SUPABASE_ANON_KEY?: string;
  }
}

const url = import.meta.env.VITE_SUPABASE_URL ?? "";
const anonKey = import.meta.env.VITE_SUPABASE_ANON_KEY ?? "";

/** Whether the app has Supabase credentials in `.env`. Auth is disabled if false. */
export const supabaseConfigured: boolean = url.length > 0 && anonKey.length > 0;

/**
 * Returns a real Supabase client when credentials are configured. When they
 * aren't, returns a placeholder client that points at a stub URL — useful for
 * keeping the rest of the app simple (it can still call methods; they'll just
 * fail at request time). The UI checks `supabaseConfigured` before trying to
 * use the client for anything that would actually hit the network.
 */
export const supabase: SupabaseClient = createClient(
  url || "https://stub.supabase.co",
  anonKey || "stub-anon-key",
  {
    auth: {
      persistSession: true,
      autoRefreshToken: true,
      detectSessionInUrl: false,
    },
  },
);
