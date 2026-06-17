/**
 * LiveToaster — global, fixed-position real-time toast stack for leave lifecycle
 * events (bog-6 Task 3 / SC 2). Mounted once at the app root so an approval on the
 * manager's device pops a success toast on the employee's active web/desktop/android
 * client instantly — no page reload. Presentational only; the stream + lifecycle
 * live in useLeaveNotifications.
 */
import { useLeaveNotifications } from "../hooks/useLeaveNotifications";

const TONE: Record<string, string> = {
  ok: "border-mint/40 bg-mint/10 text-mint",
  err: "border-rose/40 bg-rose/10 text-rose",
  info: "border-cyan/40 bg-cyan/10 text-cyan",
};
const GLYPH: Record<string, string> = { ok: "✓", err: "✕", info: "🌴" };

export function LiveToaster() {
  const { toasts, dismiss } = useLeaveNotifications();
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-5 right-5 z-[100] flex flex-col gap-2 w-[320px] pointer-events-none">
      {toasts.map((t) => (
        <div
          key={t.id}
          onClick={() => dismiss(t.id)}
          className={`pointer-events-auto cursor-pointer glass rounded-xl border px-4 py-3 shadow-2xl flex gap-3 items-start animate-fade-in ${TONE[t.tone]}`}
          style={{ background: "var(--color-surface)" }}
          role="status"
        >
          <span className="text-[16px] leading-none mt-0.5">{GLYPH[t.tone]}</span>
          <div className="flex-1 min-w-0">
            <div className="text-[13px] font-semibold leading-snug">{t.title}</div>
            {t.body && <div className="text-[11.5px] text-dim mt-0.5 line-clamp-2">{t.body}</div>}
          </div>
        </div>
      ))}
    </div>
  );
}
