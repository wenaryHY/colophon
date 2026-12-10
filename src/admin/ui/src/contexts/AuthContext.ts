import { createContext, useContext } from 'react';
import type { CurrentUser } from '../types';

export interface RegisterData {
  username: string;
  email: string;
  password: string;
  display_name?: string;
  turnstile_token?: string | null;
}

export interface AuthContextValue {
  user: CurrentUser | null;
  login: (login: string, password: string, rememberMe?: boolean, turnstileToken?: string | null) => Promise<{ success: boolean; message?: string }>;
  register: (data: RegisterData) => Promise<{ success: boolean; message?: string }>;
  logout: () => Promise<void>;
  refreshUser: () => Promise<void>;
  isLoading: boolean;
}

export const AuthContext = createContext<AuthContextValue | null>(null);

export function useAuth() {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAuth must be used within AuthProvider');
  return ctx;
}
