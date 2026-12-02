import { useEffect, useState } from 'react';
import { useRouter } from 'next/router';
import { useAuth } from '../context/AuthContext';
import LoadingScreen from '../components/ui/LoadingScreen';
import api from '../lib/api';

const hasRequiredRole = (user, requiredRole) => {
  if (!requiredRole) return true;
  const allowedRoles = Array.isArray(requiredRole)
    ? requiredRole
    : requiredRole === 'ADMIN'
      ? ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'FINANCE', 'INVENTORY', 'READ_ONLY']
      : [requiredRole];
  return allowedRoles.includes(user?.role);
};

/**
 * Protects a page by requiring authentication (and optionally a specific role).
 * Redirects unauthenticated users to `redirectTo` and wrong-role users to '/'.
 *
 * @param {Object} options
 * @param {string|null} options.requiredRole - e.g. 'ADMIN'. Null = any authenticated user.
 * @param {string} options.redirectTo - Where to send unauthenticated users.
 * @returns {{ user: object|null, isReady: boolean, LoadingComponent: React.Component|null }}
 */
export function useAuthGuard({ requiredRole = null, redirectTo = '/auth/login' } = {}) {
  const { user, loading } = useAuth();
  const router = useRouter();
  const [resolvedUser, setResolvedUser] = useState(null);

  useEffect(() => {
    if (loading) {
      return;
    }

    const token = typeof window !== 'undefined' ? localStorage.getItem('token') : null;
    if (!token) {
      router.push(redirectTo);
      return;
    }

    const effectiveUser = user || resolvedUser;
    if (effectiveUser) {
      if (!hasRequiredRole(effectiveUser, requiredRole)) {
        router.push('/');
      }
      return;
    }

    let cancelled = false;
    api.get('/api/user/profile')
      .then(({ data }) => {
        if (cancelled) return;
        setResolvedUser(data);
        if (!hasRequiredRole(data, requiredRole)) {
          router.push('/');
        }
      })
      .catch(() => {
        if (cancelled) return;
        localStorage.removeItem('token');
        router.push(redirectTo);
      });

    return () => {
      cancelled = true;
    };
  }, [user, loading, requiredRole, redirectTo, resolvedUser, router]);

  const finalUser = user || resolvedUser;

  return {
    user: finalUser,
    isReady: !loading && !!finalUser && hasRequiredRole(finalUser, requiredRole),
    LoadingComponent: loading || (!finalUser && typeof window !== 'undefined' && !!window.localStorage?.getItem('token')) ? LoadingScreen : null
  };
}
