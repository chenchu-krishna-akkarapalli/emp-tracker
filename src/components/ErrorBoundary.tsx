/**
 * ErrorBoundary — isolates a render failure to one view instead of blanking the
 * whole app. Critical on Android System Webviews, where an unsupported API in a
 * single panel (Live Monitor, Approvals) would otherwise white-screen everything.
 * Shows the error inline and lets the user retry without reloading.
 */
import { Component, type ErrorInfo, type ReactNode } from "react";

type Props = { children: ReactNode; label?: string };
type State = { error: Error | null };

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // Surfaced for remote webview debugging (adb logcat → chromium console).
    console.error(`[ErrorBoundary${this.props.label ? ` ${this.props.label}` : ""}]`, error, info.componentStack);
  }

  render() {
    if (this.state.error) {
      return (
        <div className="glass rounded-2xl p-6 space-y-3 max-w-[640px]">
          <div className="font-display text-[16px] font-semibold text-rose">
            This view hit an error{this.props.label ? ` (${this.props.label})` : ""}
          </div>
          <p className="text-[12.5px] text-dim font-mono break-words">{this.state.error.message}</p>
          <button
            onClick={() => this.setState({ error: null })}
            className="h-9 px-4 rounded-lg text-[13px] font-display font-semibold text-void
                       bg-gradient-to-br from-cyan to-violet hover:brightness-110"
          >
            Retry
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}
