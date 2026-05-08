import { BrowserRouter, NavLink, Route, Routes } from "react-router-dom";
import { useAuth } from "./hooks/useAuth";
import Chat from "./pages/Chat";
import Login from "./pages/Login";
import MeetingDetail from "./pages/MeetingDetail";
import MeetingNotes from "./pages/MeetingNotes";
import Settings from "./pages/Settings";

function Sidebar() {
  const linkClass = ({ isActive }: { isActive: boolean }) =>
    `block rounded-md px-3 py-2 text-sm font-medium transition-colors ${
      isActive
        ? "bg-gray-900 text-white"
        : "text-gray-700 hover:bg-gray-100 hover:text-gray-900"
    }`;

  return (
    <nav className="flex h-full w-56 shrink-0 flex-col gap-1 border-r border-gray-200 bg-gray-50 p-3">
      <div className="px-3 pb-2 pt-1 text-base font-semibold text-blue-600">
        Littlebird
      </div>
      <NavLink to="/" end className={linkClass}>
        Chat
      </NavLink>
      <NavLink to="/meetings" className={linkClass}>
        Meeting Notes
      </NavLink>
      <NavLink to="/settings" className={linkClass}>
        Settings
      </NavLink>
    </nav>
  );
}

function AppShell() {
  return (
    <div className="flex h-screen w-screen overflow-hidden bg-white text-gray-900">
      <Sidebar />
      <main className="flex min-h-0 flex-1 flex-col px-8 py-6">
        <Routes>
          <Route path="/" element={<Chat />} />
          <Route path="/meetings" element={<MeetingNotes />} />
          <Route path="/meetings/:id" element={<MeetingDetail />} />
          <Route path="/settings" element={<Settings />} />
        </Routes>
      </main>
    </div>
  );
}

export default function App() {
  const auth = useAuth();

  // While Supabase determines session at startup, show a placeholder.
  if (auth.loading) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-white text-sm text-gray-500">
        Loading…
      </div>
    );
  }

  // If Supabase env vars aren't set, skip auth entirely (Phase 1 dev mode).
  // If they are set but the user isn't signed in, show the Login page.
  const requireAuth = auth.configured && !auth.session;

  return (
    <BrowserRouter>
      {requireAuth ? (
        <div className="h-screen w-screen bg-white text-gray-900">
          <Login />
        </div>
      ) : (
        <AppShell />
      )}
    </BrowserRouter>
  );
}
