/**
 * Aurora Core shell — registry-driven, one codebase, three surfaces:
 *   ≥768px → 3-zone desktop shell (rail · child sidebar · top bar)
 *   <768px → mobile hybrid thumb shell (chip nav · bottom tabs)
 * Nav, breadcrumbs, and canvases all render from src/modules/registry.tsx —
 * the component integration of every `.source_playbook/core_modules` playbook.
 */
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { HashRouter, Routes, Route, Navigate, useParams, useNavigate } from "react-router-dom";
import "./App.css";
import { NotificationBell } from "./components/NotificationBell";
import { LiveToaster } from "./components/LiveToaster";
import { Switch } from "./components/ui";
import { transport } from "./lib/transport";
import { useIsMobile } from "./lib/useIsMobile";
import { HomeView } from "./modules/home/HomeView";
import { AuthProvider, useAuth } from "./modules/rbac/AuthProvider";
import { AuthoritativeClockProvider } from "./hooks/AuthoritativeClockProvider";
import { ErrorBoundary } from "./components/ErrorBoundary";
import {
  COMPONENT_MAP,
  type GroupId,
  getModule,
  SpecView,
} from "./modules/registry";

function usePrivacyTheme() {
  const [masked, setMasked] = useState(false);
  const [dark, setDark] = useState(true);
  const toggleMask = (next: boolean) => {
    setMasked(next);
    document.body.classList.toggle("masked", next);
  };
  const toggleDark = (next: boolean) => {
    setDark(next);
    document.documentElement.classList.toggle("light", !next);
  };
  return { masked, dark, toggleMask, toggleDark };
}

type Nav = { group: GroupId; moduleId: string | null };

function Canvas({ nav }: { nav: Nav }) {
  const { session } = useAuth();
  if (nav.group === "home" || !nav.moduleId) return <HomeView />;

  const component = session?.navigation_tree
    .flatMap(m => m.components)
    .find(c => c.slug === nav.moduleId);

  if (!component) return <HomeView />;

  const ViewComponent = COMPONENT_MAP[component.component_path];
  if (ViewComponent) {
    return (
      <ErrorBoundary label={component.name}>
        <ViewComponent />
      </ErrorBoundary>
    );
  }

  const modDef = getModule(nav.moduleId);
  if (modDef) {
    return (
      <ErrorBoundary label={modDef.name}>
        <SpecView def={modDef} />
      </ErrorBoundary>
    );
  }

  return <div className="text-faint font-mono text-[12.5px]">Component spec: {component.component_path}</div>;
}

function LoginView() {
  const { login } = useAuth();
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const getDeviceDetails = async (): Promise<{
    os: string;
    cpu: string;
    ram: string;
    ip: string;
    latitude: number | null;
    longitude: number | null;
  }> => {
    let os = "Unknown OS";
    const ua = navigator.userAgent;
    if (ua.indexOf("Win") !== -1) os = "Windows";
    else if (ua.indexOf("Mac") !== -1) os = "macOS";
    else if (ua.indexOf("X11") !== -1) os = "Unix";
    else if (ua.indexOf("Linux") !== -1) os = "Linux";

    const cpu = `${navigator.hardwareConcurrency || 4} Cores`;
    const ram = `${(navigator as any).deviceMemory || 8} GB`;

    let ip = "127.0.0.1";
    try {
      const res = await fetch("https://api.ipify.org?format=json");
      if (res.ok) {
        const data = await res.json();
        ip = data.ip;
      }
    } catch (e) {
      ip = "192.168.1.100";
    }

    let latitude: number | null = null;
    let longitude: number | null = null;
    if ("geolocation" in navigator) {
      try {
        const pos = await new Promise<GeolocationPosition>((resolve, reject) => {
          navigator.geolocation.getCurrentPosition(resolve, reject, { timeout: 3000 });
        });
        latitude = pos.coords.latitude;
        longitude = pos.coords.longitude;
      } catch (err) {
        console.warn("Geolocation permission blocked or timed out");
      }
    }

    return { os, cpu, ram, ip, latitude, longitude };
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const device = await getDeviceDetails();
      await login(
        code.trim().toUpperCase(),
        password,
        device.os,
        device.cpu,
        device.ram,
        device.ip,
        device.latitude,
        device.longitude
      );
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="min-h-screen grid place-items-center p-6">
      <div className="glass rounded-3xl p-8 w-full max-w-[420px] space-y-5">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl grid place-items-center font-display font-semibold text-sm text-void bg-gradient-to-br from-cyan to-violet glow-active">
            ET
          </div>
          <div className="min-w-0">
            <div className="font-display text-[18px] font-semibold leading-tight">Employee Tracker</div>
            <div className="text-[11.5px] text-faint">
              zero-trust HRMS · <span className="font-mono text-cyan uppercase">{transport.surface}</span>{" "}
              {transport.surface === "desktop" ? "· session in the Rust core" : "· hub session"}
            </div>
          </div>
        </div>

        <form onSubmit={submit} className="space-y-3">
          <label className="block space-y-1.5">
            <span className="text-[11px] font-mono tracking-wider text-faint">EMPLOYEE CODE OR EMAIL</span>
            <input
              autoFocus
              autoComplete="username"
              value={code}
              onChange={(e) => setCode(e.currentTarget.value)}
              placeholder="EMP-1000 or email"
              className="w-full rounded-xl border border-line bg-glass px-3.5 py-2.5 text-[14px]
                         font-mono text-ink placeholder:text-faint outline-none transition focus:border-cyan/60"
            />
          </label>
          <label className="block space-y-1.5">
            <span className="text-[11px] font-mono tracking-wider text-faint">PASSWORD</span>
            <input
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.currentTarget.value)}
              placeholder="Enter password"
              className="w-full rounded-xl border border-line bg-glass px-3.5 py-2.5 text-[14px]
                         font-mono text-ink placeholder:text-faint outline-none transition focus:border-cyan/60"
            />
          </label>
          <button
            type="submit"
            disabled={busy || code.trim().length < 4 || password.length === 0}
            className="w-full h-11 rounded-xl font-display font-semibold text-[14px] text-void
                       bg-gradient-to-br from-cyan to-violet glow-active transition
                       hover:brightness-110 disabled:opacity-50"
          >
            {busy ? "Validating…" : "Enter workspace"}
          </button>
        </form>

        {error && (
          <div className="rounded-xl px-4 py-3 text-[13px] border border-rose/35 bg-rose/10 text-rose">
            {error}
          </div>
        )}

        <div className="text-[11px] text-faint leading-relaxed space-y-1">
          <div>Demo identities (click to autofill):</div>
          <div>
            • <button type="button" onClick={() => { setCode("EMP-1000"); setPassword("KrishnaHRSecure2026!"); }} className="font-mono text-cyan">EMP-1000</button> (HR Admin: Krishna.hr@gmail.com)
          </div>
          <div>
            • <button type="button" onClick={() => { setCode("EMP-2000"); setPassword("KrishnaNord2026!"); }} className="font-mono text-cyan">EMP-2000</button> (PM: krishnanord@gmail.com)
          </div>
          <div>
            • <button type="button" onClick={() => { setCode("EMP-3000"); setPassword("KrishnaCanCan2026!"); }} className="font-mono text-cyan">EMP-3000</button> (TL: krishnacancan143@gmail.com)
          </div>
          <div>
            • <button type="button" onClick={() => { setCode("EMP-5000"); setPassword("KrishnaSecure2026!"); }} className="font-mono text-cyan">EMP-5000</button> (Executive: akkarapallichenchukrishna@gmail.com)
          </div>
        </div>
      </div>
    </div>
  );
}

// ── desktop shell ─────────────────────────────────────────────────────────────

function DesktopShell({ nav, setNav, children }: { nav: Nav; setNav: (n: Nav) => void; children: ReactNode }) {
  const { session, logout } = useAuth();
  const { masked, dark, toggleMask, toggleDark } = usePrivacyTheme();

  const navTree = session?.navigation_tree ?? [];

  const homeGroup = { id: "home" as const, label: "Home", glyph: "◆", sub: "zero-click dashboard", components: [] };

  const dynamicGroups = useMemo(() => {
    return [
      homeGroup,
      ...navTree.map(m => {
        let glyph = "◆";
        if (m.slug === "people") glyph = "✦";
        else if (m.slug === "time") glyph = "◔";
        else if (m.slug === "money") glyph = "▣";
        else if (m.slug === "growth") glyph = "↗";
        else if (m.slug === "pulse") glyph = "∿";
        else if (m.slug === "intel") glyph = "✧";
        else if (m.slug === "control") glyph = "⛨";

        return {
          id: m.slug as GroupId,
          label: m.name,
          glyph,
          sub: m.components.map(c => c.name).join(" · "),
          components: m.components
        };
      })
    ];
  }, [navTree]);

  const groupDef = dynamicGroups.find((g) => g.id === nav.group) ?? dynamicGroups[0];
  const items = groupDef.components;
  const activeModule = nav.moduleId ? groupDef.components.find(c => c.slug === nav.moduleId) : null;

  const openGroup = (id: GroupId) => {
    const g = dynamicGroups.find(dg => dg.id === id);
    const first = g?.components?.[0];
    setNav({ group: id, moduleId: id === "home" ? null : (first?.slug ?? null) });
  };

  return (
    <div className="h-screen flex overflow-hidden">
      {/* L1 · icon rail — all groups, registry-driven */}
      <aside className="w-[72px] shrink-0 flex flex-col items-center py-4 gap-1.5 border-r border-line bg-surface">
        <div className="w-10 h-10 rounded-xl grid place-items-center mb-3 font-display font-semibold text-sm text-void bg-gradient-to-br from-cyan to-violet">
          ET
        </div>
        {dynamicGroups.map((g) => (
          <button
            key={g.id}
            title={g.label}
            onClick={() => openGroup(g.id)}
            className={`w-11 h-11 rounded-[14px] grid place-items-center text-[16px] transition ${
              g.id === nav.group
                ? "text-void bg-gradient-to-br from-cyan to-violet glow-active"
                : "text-dim hover:bg-glasshi hover:text-ink"
            }`}
          >
            {g.glyph}
          </button>
        ))}
        <div className="mt-auto w-9 h-9 rounded-full grid place-items-center text-[11px] font-semibold bg-glasshi">
          {session?.employee_code.slice(-2)}
        </div>
      </aside>

      {/* L2 · child sidebar — the active group's modules */}
      <aside className="w-[232px] shrink-0 flex flex-col py-5 px-3 gap-1 border-r border-line bg-surface">
        <div className="px-3 mb-2">
          <div className="font-display text-[15px] font-semibold">{groupDef.label}</div>
          <div className="text-[11px] text-faint">{groupDef.sub}</div>
        </div>
        {nav.group === "home" ? (
          <div className="px-3 py-2 text-[12.5px] text-dim leading-relaxed">
            Zero-click overview. Pick a group on the rail to enter its modules.
          </div>
        ) : (
          <>
            <div className="px-3 pt-2 pb-1 text-[10px] font-mono tracking-[0.12em] text-faint">MODULES</div>
            {items.map((m) => (
              <button
                key={m.slug}
                onClick={() => setNav({ group: nav.group, moduleId: m.slug })}
                className={`flex items-center px-3 py-2 rounded-[10px] text-[13.5px] text-left transition ${
                  m.slug === nav.moduleId
                    ? "text-ink bg-gradient-to-br from-cyan/15 to-violet/15 shadow-[inset_0_0_0_1px_rgba(34,211,238,0.3)]"
                    : "text-dim hover:bg-glasshi hover:text-ink"
                }`}
              >
                {m.name}
              </button>
            ))}
          </>
        )}
        <div className="mt-auto glass rounded-2xl p-3 mx-1">
          <div className="text-[10px] font-mono text-faint">LEDGER</div>
          <div className="flex items-center gap-2 mt-1 text-[12px] text-mint">
            <span className="w-2 h-2 rounded-full pulse-dot bg-mint" />
            append-only · hash-chained
          </div>
        </div>
      </aside>

      {/* main */}
      <main className="flex-1 min-w-0 flex flex-col">
        <header className="h-[56px] shrink-0 flex items-center gap-4 px-5 border-b border-line bg-surface">
          <div className="text-[13px] text-dim">
            {groupDef.label}
            {activeModule && (
              <>
                {" "}<span className="text-faint">/</span> <span className="text-ink">{activeModule.name}</span>
              </>
            )}
          </div>
          <div className="ml-auto flex items-center gap-4">
            <Switch label="◑ MASK" checked={masked} onToggle={toggleMask} />
            <Switch label="☾ DARK" checked={dark} onToggle={toggleDark} />
          </div>
          <NotificationBell />
          <div className="flex items-center gap-2 pl-3 border-l border-line">
            <span className="font-mono text-[11.5px] text-cyan">{session?.employee_code}</span>
            <button
              onClick={() => void logout()}
              className="text-[12px] text-dim hover:text-rose transition px-2 py-1 rounded-lg hover:bg-glasshi"
            >
              Sign out
            </button>
          </div>
        </header>
        <section className="flex-1 overflow-y-auto p-6">{children}</section>
      </main>
    </div>
  );
}

// ── mobile hybrid shell ───────────────────────────────────────────────────────



function MobileShell({ nav, setNav, children }: { nav: Nav; setNav: (n: Nav) => void; children: ReactNode }) {
  const { session, logout } = useAuth();
  const { masked, toggleMask } = usePrivacyTheme();

  const navTree = session?.navigation_tree ?? [];
  const homeGroup = { id: "home" as const, label: "Home", glyph: "◆", sub: "zero-click dashboard", components: [] };
  const dynamicGroups = useMemo(() => {
    return [
      homeGroup,
      ...navTree.map(m => {
        let glyph = "◆";
        if (m.slug === "people") glyph = "✦";
        else if (m.slug === "time") glyph = "◔";
        else if (m.slug === "money") glyph = "▣";
        else if (m.slug === "growth") glyph = "↗";
        else if (m.slug === "pulse") glyph = "∿";
        else if (m.slug === "intel") glyph = "✧";
        else if (m.slug === "control") glyph = "⛨";

        return {
          id: m.slug as GroupId,
          label: m.name,
          glyph,
          sub: m.components.map(c => c.name).join(" · "),
          components: m.components
        };
      })
    ];
  }, [navTree]);

  const groupDef = dynamicGroups.find((g) => g.id === nav.group) ?? dynamicGroups[0];
  const activeModule = nav.moduleId ? groupDef.components.find(c => c.slug === nav.moduleId) : null;
  const chips = groupDef.components;

  const mobileTabs = useMemo(() => {
    return dynamicGroups.map(g => {
      let label = g.label.toUpperCase();
      if (g.id === "home") label = "HOME";
      const firstComp = g.components?.[0];
      return {
        id: g.id,
        label,
        glyph: g.glyph,
        nav: { group: g.id, moduleId: g.id === "home" ? null : (firstComp?.slug ?? null) }
      };
    });
  }, [dynamicGroups]);

  return (
    <div className="h-screen flex flex-col overflow-hidden">
      <header className="shrink-0 flex items-center gap-3 px-4 pt-3 pb-2.5 border-b border-line bg-surface">
        <div className="w-8 h-8 rounded-lg grid place-items-center font-display font-semibold text-[11px] text-void bg-gradient-to-br from-cyan to-violet">
          ET
        </div>
        <div className="min-w-0">
          <div className="font-display text-[15px] font-semibold leading-none">
            {activeModule?.name ?? "Home"}
          </div>
          <div className="text-[10px] text-faint mt-0.5 font-mono">
            {session?.employee_code} · {transport.surface.toUpperCase()}
          </div>
        </div>
        <div className="ml-auto flex items-center gap-3">
          <Switch label="MASK" checked={masked} onToggle={toggleMask} />
          <NotificationBell />
          <button onClick={() => void logout()} className="text-[11px] text-dim hover:text-rose px-2 py-1 rounded-lg">
            Exit
          </button>
        </div>
      </header>

      {chips.length > 0 && (
        <nav className="shrink-0 flex gap-2 px-4 py-2.5 overflow-x-auto border-b border-line">
          {chips.map((m) => (
            <button
              key={m.slug}
              onClick={() => setNav({ group: nav.group, moduleId: m.slug })}
              className={`shrink-0 px-3.5 py-1.5 rounded-full text-[12px] border ${
                m.slug === nav.moduleId
                  ? "border-cyan/35 text-ink bg-gradient-to-br from-cyan/15 to-violet/15"
                  : "border-line text-faint bg-glass"
              }`}
            >
              {m.name}
            </button>
          ))}
        </nav>
      )}

      <main className="flex-1 overflow-y-auto p-4">{children}</main>

      <nav className="shrink-0 flex border-t border-line bg-surface pb-[env(safe-area-inset-bottom)]">
        {mobileTabs.map((t) => {
          const active = t.nav?.group === nav.group;
          return (
            <button
              key={t.id}
              onClick={() => t.nav && setNav(t.nav)}
              disabled={!t.nav}
              className={`flex-1 flex flex-col items-center gap-1 py-2.5 font-mono text-[9.5px] tracking-wide transition ${
                active ? "text-cyan" : t.nav ? "text-faint" : "text-faint opacity-40"
              }`}
            >
              <span className="text-[16px] leading-none">{t.glyph}</span>
              {t.label}
            </button>
          );
        })}
      </nav>
    </div>
  );
}

// ── workspace ─────────────────────────────────────────────────────────────────

function WorkspaceRouted() {
  const { group: rawGroup, moduleId: rawModule } = useParams<{ group?: string; moduleId?: string }>();
  const navigate = useNavigate();
  const { session, loading } = useAuth();
  const isMobile = useIsMobile();

  const navTree = session?.navigation_tree ?? [];

  const nav: Nav = useMemo(() => {
    if (!rawGroup || rawGroup === "home")
      return { group: "home", moduleId: null };

    const moduleItem = navTree.find(m => m.slug === rawGroup);
    if (!moduleItem) return { group: "home", moduleId: null };

    const componentItem = rawModule ? moduleItem.components.find(c => c.slug === rawModule) : null;
    const moduleId = componentItem ? (rawModule ?? null) : (moduleItem.components[0]?.slug ?? null);

    return { group: rawGroup as GroupId, moduleId };
  }, [rawGroup, rawModule, navTree]);

  const setNav = (n: Nav) => {
    if (n.group === "home" || !n.moduleId) {
      navigate("/workspace/home");
    } else {
      navigate(`/workspace/${n.group}/${n.moduleId}`);
    }
  };

  useEffect(() => {
    if (!session) return;
    void transport.executePendingReleases();
  }, [session?.employee_code]);

  if (loading) {
    return (
      <div className="min-h-screen grid place-items-center text-faint font-mono text-[12px]">
        restoring session…
      </div>
    );
  }
  if (!session) return <LoginView />;

  const content = <Canvas nav={nav} />;
  return (
    <>
      {isMobile ? (
        <MobileShell nav={nav} setNav={setNav}>{content}</MobileShell>
      ) : (
        <DesktopShell nav={nav} setNav={setNav}>{content}</DesktopShell>
      )}
      {/* Global real-time leave toast stream — applies to every surface (bog-6 §3). */}
      <LiveToaster />
    </>
  );
}

function App() {
  return (
    <HashRouter>
      <AuthProvider>
        <AuthoritativeClockProvider>
          <Routes>
            <Route path="/workspace/:group/:moduleId" element={<WorkspaceRouted />} />
            <Route path="/workspace/:group" element={<WorkspaceRouted />} />
            <Route path="/workspace" element={<WorkspaceRouted />} />
            <Route path="*" element={<Navigate to="/workspace/home" replace />} />
          </Routes>
        </AuthoritativeClockProvider>
      </AuthProvider>
    </HashRouter>
  );
}

export default App;
