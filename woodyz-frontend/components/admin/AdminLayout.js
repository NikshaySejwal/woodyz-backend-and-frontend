import { useEffect, useMemo, useState } from 'react';
import Head from 'next/head';
import Link from 'next/link';
import { useRouter } from 'next/router';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import LoadingScreen from '../ui/LoadingScreen';
import api from '../../lib/api';

const NAV_ITEMS = [
  { href: '/admin/overview', key: 'overview', icon: 'ph:squares-four-bold', label: 'Overview' },
  { href: '/admin/sales', key: 'sales', icon: 'ph:shopping-bag-open-bold', label: 'Sales & Orders', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'READ_ONLY'] },
  { href: '/admin', key: 'products', icon: 'ph:cube-bold', label: 'Products', roles: ['ADMIN', 'SUPER_ADMIN'] },
  { href: '/admin/manufacturing', key: 'manufacturing', icon: 'ph:factory-bold', label: 'Manufacturing', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'INVENTORY', 'READ_ONLY'] },
  { href: '/admin/customers', key: 'customers', icon: 'ph:users-three-bold', label: 'Customers & Leads', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'READ_ONLY'] },
  { href: '/admin/billing', key: 'billing', icon: 'ph:receipt-bold', label: 'Billing', roles: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'] },
  { href: '/admin/inventory', key: 'inventory', icon: 'ph:package-bold', label: 'Inventory & Purchases', roles: ['ADMIN', 'SUPER_ADMIN', 'INVENTORY', 'READ_ONLY'] },
  { href: '/admin/analytics', key: 'reports', icon: 'ph:chart-line-up-bold', label: 'Reports', roles: ['ADMIN', 'SUPER_ADMIN'] },
  { href: '/admin/connections', key: 'connections', icon: 'ph:plugs-connected-bold', label: 'Connections' },
  { href: '/admin/users', key: 'team', icon: 'ph:gear-bold', label: 'Team & Settings', roles: ['ADMIN', 'SUPER_ADMIN'] },
];

const QUICK_ACTIONS = [
  { label: 'New product', href: '/admin?create=product', roles: ['ADMIN', 'SUPER_ADMIN'] },
  { label: 'New manufacturing lead', href: '/admin/manufacturing?tab=quotes&create=lead', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING'] },
  { label: 'New estimate', href: '/admin/manufacturing?tab=estimates&create=1', roles: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING'] },
];

const LEGACY_TOOLS = [
  { href: '/admin/support', label: 'Support' },
  { href: '/admin/manufacturing-quotes', label: 'Quote requests' },
  { href: '/admin/coupons', label: 'Coupons' },
  { href: '/admin/config', label: 'Store configuration' },
];

export default function AdminLayout({ activeTab, loadingMessage = 'Securing workspace…', isReady = true, children }) {
  const { isReady: authReady, user } = useAuthGuard({ requiredRole: 'ADMIN', redirectTo: '/' });
  const router = useRouter();
  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [quickOpen, setQuickOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [recordResults, setRecordResults] = useState([]);
  const [searchLoading, setSearchLoading] = useState(false);
  const [searchError, setSearchError] = useState('');

  useEffect(() => {
    setCollapsed(window.localStorage.getItem('woodyz-admin-sidebar-collapsed') === 'true');
  }, []);

  useEffect(() => {
    const handleShortcut = (event) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setSearchOpen(true);
        window.setTimeout(() => document.getElementById('admin-global-search')?.focus(), 0);
      }
      if (event.key === 'Escape') {
        setMobileOpen(false);
        setQuickOpen(false);
        setSearchOpen(false);
      }
    };
    window.addEventListener('keydown', handleShortcut);
    return () => window.removeEventListener('keydown', handleShortcut);
  }, []);

  const currentPath = router.asPath.split('?')[0];
  const visibleNavItems = useMemo(() => NAV_ITEMS.filter((item) => !item.roles || item.roles.includes(user?.role)), [user?.role]);
  const visibleQuickActions = useMemo(() => QUICK_ACTIONS.filter((item) => item.roles.includes(user?.role)), [user?.role]);
  const visibleLegacyTools = ['ADMIN', 'SUPER_ADMIN'].includes(user?.role) ? LEGACY_TOOLS : [];
  const searchResults = useMemo(() => {
    const query = search.trim().toLowerCase();
    return query ? visibleNavItems.filter((item) => item.label.toLowerCase().includes(query)) : visibleNavItems.slice(0, 5);
  }, [search, visibleNavItems]);

  useEffect(() => {
    const query = search.trim();
    if (!searchOpen || query.length < 2) {
      setRecordResults([]);
      setSearchError('');
      return undefined;
    }
    let active = true;
    setSearchLoading(true);
    setSearchError('');
    const timeout = window.setTimeout(() => {
      api.get('/api/admin/search', { params: { q: query } })
        .then(({ data }) => { if (active) setRecordResults(data); })
        .catch(() => { if (active) setSearchError('Record search is temporarily unavailable.'); })
        .finally(() => { if (active) setSearchLoading(false); });
    }, 250);
    return () => {
      active = false;
      window.clearTimeout(timeout);
    };
  }, [search, searchOpen]);

  const toggleSidebar = () => {
    const next = !collapsed;
    setCollapsed(next);
    window.localStorage.setItem('woodyz-admin-sidebar-collapsed', String(next));
  };
  const sidebar = (
    <div className="flex h-full flex-col">
      <div className="flex h-20 items-center justify-between border-b border-slate-200 px-5">
        {!collapsed && <Link href="/admin/overview" className="text-lg font-extrabold tracking-tight text-slate-900 no-underline">WOODYZ <span className="font-medium text-slate-500">Operations</span></Link>}
        <button type="button" onClick={toggleSidebar} aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} className="hidden rounded-lg p-2 text-slate-500 hover:bg-slate-100 lg:block">
          <iconify-icon icon={collapsed ? 'ph:sidebar-simple-bold' : 'ph:sidebar-simple-bold'} class="text-xl" />
        </button>
        <button type="button" onClick={() => setMobileOpen(false)} aria-label="Close navigation" className="rounded-lg p-2 text-slate-500 hover:bg-slate-100 lg:hidden">
          <iconify-icon icon="ph:x-bold" class="text-xl" />
        </button>
      </div>
      <nav aria-label="Admin navigation" className="flex-1 space-y-1 overflow-y-auto p-3">
        {visibleNavItems.map((item) => {
          const active = activeTab === item.key || currentPath === item.href;
          return (
            <Link key={item.key} href={item.href} title={collapsed ? item.label : undefined} onClick={() => setMobileOpen(false)}
              className={`flex items-center gap-3 rounded-xl px-3 py-3 text-sm font-semibold no-underline transition ${active ? 'bg-slate-900 text-white shadow-sm' : 'text-slate-600 hover:bg-slate-100 hover:text-slate-950'}`}>
              <iconify-icon icon={item.icon} class="text-xl" />
              {!collapsed && <span>{item.label}</span>}
            </Link>
          );
        })}
        {!collapsed && (
          <div className="mt-7 border-t border-slate-200 pt-5">
            <p className="px-3 pb-2 text-[10px] font-bold uppercase tracking-[0.18em] text-slate-400">Existing tools</p>
            {visibleLegacyTools.map((item) => (
              <Link key={item.href} href={item.href} onClick={() => setMobileOpen(false)} className="block rounded-lg px-3 py-2 text-xs font-semibold text-slate-500 no-underline hover:bg-slate-100 hover:text-slate-900">{item.label}</Link>
            ))}
          </div>
        )}
      </nav>
      <div className="border-t border-slate-200 p-4">
        <Link href="/" className="flex items-center gap-3 rounded-xl px-3 py-2 text-sm font-semibold text-slate-500 no-underline hover:bg-slate-100 hover:text-slate-900">
          <iconify-icon icon="ph:arrow-up-right-bold" class="text-lg" />
          {!collapsed && 'View storefront'}
        </Link>
      </div>
    </div>
  );

  if (!authReady || !isReady) return <LoadingScreen message={loadingMessage} />;

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <Head><meta name="robots" content="noindex,nofollow" /></Head>
      {mobileOpen && <button type="button" aria-label="Close navigation overlay" onClick={() => setMobileOpen(false)} className="fixed inset-0 z-40 bg-slate-950/40 lg:hidden" />}
      <aside className={`fixed inset-y-0 left-0 z-50 hidden border-r border-slate-200 bg-white transition-[width] lg:block ${collapsed ? 'w-[76px]' : 'w-64'}`}>{sidebar}</aside>
      <aside className={`fixed inset-y-0 left-0 z-50 w-[min(20rem,85vw)] border-r border-slate-200 bg-white shadow-xl transition-transform lg:hidden ${mobileOpen ? 'translate-x-0' : '-translate-x-full'}`}>{sidebar}</aside>
      <div className={`min-h-screen transition-[padding] ${collapsed ? 'lg:pl-[76px]' : 'lg:pl-64'}`}>
        <header className="sticky top-0 z-30 flex h-16 items-center gap-3 border-b border-slate-200 bg-white/95 px-4 backdrop-blur sm:px-7">
          <button type="button" onClick={() => setMobileOpen(true)} aria-label="Open navigation" className="rounded-lg p-2 text-slate-600 hover:bg-slate-100 lg:hidden"><iconify-icon icon="ph:list-bold" class="text-xl" /></button>
          <div className="relative min-w-0 flex-1">
            <button type="button" onClick={() => setSearchOpen(true)} className="flex w-full max-w-xl items-center gap-3 rounded-xl border border-slate-200 bg-slate-50 px-3 py-2 text-left text-sm text-slate-500 hover:border-slate-300">
              <iconify-icon icon="ph:magnifying-glass-bold" class="text-lg" /><span className="flex-1">Search workspace…</span><kbd className="hidden rounded border border-slate-200 bg-white px-1.5 py-0.5 text-[10px] sm:inline">Ctrl K</kbd>
            </button>
          </div>
          <div className="relative">
            <button type="button" aria-expanded={quickOpen} onClick={() => setQuickOpen(!quickOpen)} className="inline-flex items-center gap-2 rounded-xl bg-slate-900 px-3 py-2 text-sm font-bold text-white hover:bg-slate-700 sm:px-4"><iconify-icon icon="ph:plus-bold" /> <span className="hidden sm:inline">Create</span></button>
            {quickOpen && <div className="absolute right-0 mt-2 w-56 rounded-xl border border-slate-200 bg-white p-2 shadow-xl">{visibleQuickActions.map((item) => <Link key={item.label} href={item.href} onClick={() => setQuickOpen(false)} className="block rounded-lg px-3 py-2 text-sm font-medium text-slate-700 no-underline hover:bg-slate-100">{item.label}</Link>)}</div>}
          </div>
          <div className="hidden border-l border-slate-200 pl-4 text-right sm:block">
            <p className="max-w-40 truncate text-sm font-bold">{user?.username || 'Staff'}</p>
            <p className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">{(user?.role || 'staff').replaceAll('_', ' ')}</p>
          </div>
        </header>
        <main className="mx-auto w-full max-w-[1600px] p-4 sm:p-7 lg:p-9">{children}</main>
      </div>
      {searchOpen && (
        <div className="fixed inset-0 z-[60] flex items-start justify-center bg-slate-950/40 px-4 pt-[12vh]" onMouseDown={(event) => { if (event.target === event.currentTarget) setSearchOpen(false); }}>
          <section role="dialog" aria-modal="true" aria-labelledby="admin-search-title" className="w-full max-w-xl overflow-hidden rounded-2xl bg-white shadow-2xl">
            <h2 id="admin-search-title" className="sr-only">Search admin workspace</h2>
            <div className="flex items-center gap-3 border-b border-slate-200 px-4">
              <iconify-icon icon="ph:magnifying-glass-bold" class="text-xl text-slate-400" />
              <input id="admin-global-search" value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search pages and modules…" className="h-14 min-w-0 flex-1 outline-none" autoComplete="off" />
              <kbd className="rounded border border-slate-200 px-1.5 py-1 text-[10px] text-slate-400">ESC</kbd>
            </div>
            <div className="max-h-80 overflow-y-auto p-2">
              {!!searchResults.length && <p className="px-3 pb-1 pt-2 text-[10px] font-bold uppercase tracking-wider text-slate-400">Workspace</p>}
              {searchResults.map((item) => <Link key={item.href} href={item.href} onClick={() => { setSearchOpen(false); setSearch(''); }} className="flex items-center gap-3 rounded-xl px-3 py-3 text-sm font-semibold text-slate-700 no-underline hover:bg-slate-100"><iconify-icon icon={item.icon} class="text-xl text-slate-400" />{item.label}</Link>)}
              {search.trim().length >= 2 && <p className="px-3 pb-1 pt-3 text-[10px] font-bold uppercase tracking-wider text-slate-400">Records</p>}
              {searchLoading && <p className="px-3 py-3 text-sm text-slate-500">Searching records…</p>}
              {searchError && <p role="alert" className="px-3 py-3 text-sm text-red-700">{searchError}</p>}
              {recordResults.map((item) => <Link key={`${item.type}-${item.href}-${item.title}`} href={item.href} onClick={() => { setSearchOpen(false); setSearch(''); }} className="block rounded-xl px-3 py-3 no-underline hover:bg-slate-100"><span className="float-right rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-bold text-slate-500">{item.type}</span><p className="text-sm font-semibold text-slate-800">{item.title}</p><p className="mt-1 text-xs text-slate-500">{item.detail}</p></Link>)}
              {!searchLoading && !searchError && search.trim().length >= 2 && !searchResults.length && !recordResults.length && <p className="px-3 py-6 text-center text-sm text-slate-500">No matching records or workspace pages.</p>}
              {search.trim().length < 2 && <p className="px-3 py-2 text-[11px] text-slate-400">Type at least two characters to search records.</p>}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
