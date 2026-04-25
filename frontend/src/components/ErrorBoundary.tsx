import { Component, type ReactNode } from 'react';
import { reportError } from '../utils/reportError';

interface Props {
  children: ReactNode;
  /** Optional resetKey — when this changes, the boundary clears its error state. Pair with
   *  `useLocation().key` to recover automatically when the user navigates away. */
  resetKey?: string | number;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = { hasError: false, error: null };
  }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: React.ErrorInfo) {
    console.error('[ErrorBoundary] Caught render error:', error, errorInfo);
    reportError(error, {
      source: 'ErrorBoundary',
      context: { componentStack: errorInfo.componentStack ?? '' },
    });
  }

  componentDidUpdate(prevProps: Readonly<Props>) {
    // Recover automatically when the parent signals a logical reset (e.g., route change).
    if (this.state.hasError && prevProps.resetKey !== this.props.resetKey) {
      this.setState({ hasError: false, error: null });
    }
  }

  render() {
    if (this.state.hasError) {
      return (
        <div style={{
          display: 'flex', alignItems: 'center', justifyContent: 'center',
          minHeight: '100vh', padding: 40, textAlign: 'center',
          background: 'var(--bg)', color: 'var(--text)',
        }}>
          <div>
            <h1 style={{ fontSize: 24, marginBottom: 12, fontWeight: 600 }}>Something went wrong</h1>
            <p style={{ color: 'var(--text-dim)', marginBottom: 24, maxWidth: 400 }}>
              An unexpected error occurred. Please refresh the page to continue.
            </p>
            <code style={{
              display: 'block', padding: 16, borderRadius: 8,
              background: 'rgba(255,255,255,0.04)', fontSize: 13,
              color: 'var(--red)', marginBottom: 24, maxWidth: 500,
              overflow: 'auto', textAlign: 'left',
            }}>
              {this.state.error?.message}
            </code>
            <button
              onClick={() => window.location.reload()}
              className="btn btn-primary"
            >
              Reload Page
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
