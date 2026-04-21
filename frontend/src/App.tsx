import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom';
import { AuthProvider, useAuth } from './context/AuthContext';
import { ThemeProvider } from './context/ThemeContext';
import LandingPage from './pages/LandingPage';
import SignupPage from './pages/SignupPage';
import NdaPage from './pages/NdaPage';
import AppShell from './pages/AppShell';
import './index.css';

function ProtectedRoute({ children }: { children: React.ReactNode }) {
  const { user, loading } = useAuth();
  if (loading) return <div style={{ padding: 40, color: '#7c8ba1' }}>Loading...</div>;
  if (!user) return <Navigate to="/" replace />;
  if (!user.nda_signed_at) return <Navigate to="/nda" replace />;
  return <>{children}</>;
}

function AppRoutes() {
  return (
    <Routes>
      <Route path="/" element={<LandingPage />} />
      <Route path="/invite/:code" element={<SignupPage />} />
      <Route path="/signup" element={<SignupPage />} />
      <Route path="/nda" element={<NdaPage />} />
      <Route path="/app/*" element={<ProtectedRoute><AppShell /></ProtectedRoute>} />
    </Routes>
  );
}

function App() {
  return (
    <BrowserRouter>
      <ThemeProvider>
        <AuthProvider>
          <AppRoutes />
        </AuthProvider>
      </ThemeProvider>
    </BrowserRouter>
  );
}

export default App;
