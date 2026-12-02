import { useCallback, useEffect, useState } from 'react';
import Head from 'next/head';
import Link from 'next/link';
import AdminLayout from '../../components/admin/AdminLayout';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import api from '../../lib/api';
import { formatCurrency } from '../../lib/currency';

const METRICS = [
  { title: 'Period sales', value: '—', detail: 'Date-filtered sales reporting is not available yet.', href: '/admin/sales', roles: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'] },
  { title: 'Pending orders', value: '—', detail: 'Order status aggregation is not available yet.', href: '/admin/sales', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'READ_ONLY'] },
  { title: 'Open quotes & active jobs', value: '—', detail: 'Loading manufacturing records…', href: '/admin/manufacturing?tab=quotes', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'READ_ONLY'], computed: true },
  { title: 'Unpaid invoices', value: '—', detail: 'Loading invoice balances…', href: '/admin/billing', roles: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'], computed: true },
  { title: 'Low stock', value: '—', detail: 'Loading inventory…', href: '/admin/inventory', roles: ['ADMIN', 'SUPER_ADMIN', 'INVENTORY', 'READ_ONLY'], computed: true },
  { title: 'Connection health', value: 'Not Connected', detail: 'No external connections are configured.', href: '/admin/connections', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'READ_ONLY'] },
];

export default function AdminOverview() {
  const { isReady: authReady, user } = useAuthGuard({ requiredRole: 'ADMIN', redirectTo: '/' });
  const [manufacturing, setManufacturing] = useState(null);
  const [billing, setBilling] = useState(null);
  const [lowStock, setLowStock] = useState(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const role = user?.role;
      const requests = [
        api.get('/api/admin/manufacturing/quotes'),
        ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'INVENTORY', 'READ_ONLY'].includes(role)
          ? api.get('/api/admin/manufacturing/jobs') : Promise.resolve({ data: [] }),
        ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'].includes(role)
          ? api.get('/api/admin/billing/summary') : Promise.resolve({ data: null }),
        ['ADMIN', 'SUPER_ADMIN', 'INVENTORY', 'READ_ONLY'].includes(role)
          ? api.get('/api/admin/inventory/summary') : Promise.resolve({ data: null }),
      ];
      const [quotesResponse, jobsResponse, billingResponse, inventoryResponse] = await Promise.all(requests);
      setManufacturing({
        openQuotes: quotesResponse.data.filter((quote) => !['WON', 'LOST'].includes(quote.status)).length,
        activeJobs: jobsResponse.data.filter((job) => !['DELIVERED', 'CANCELLED'].includes(job.status)).length,
      });
      setBilling(billingResponse.data);
      setLowStock(inventoryResponse.data?.lowStockItems ?? null);
    } catch (requestError) {
      setError(requestError.response?.status === 403
        ? 'Your account does not have permission to load the available overview records.'
        : 'Overview data could not be loaded. Try again.');
    } finally {
      setLoading(false);
    }
  }, [user?.role]);

  useEffect(() => {
    if (authReady && user) load();
  }, [authReady, user, load]);

  const metrics = METRICS.filter((item) => item.roles.includes(user?.role)).map((item) => {
    if (item.title === 'Open quotes & active jobs' && manufacturing) {
      return { ...item, value: manufacturing.openQuotes + manufacturing.activeJobs, detail: `${manufacturing.openQuotes} open quotes · ${manufacturing.activeJobs} active jobs` };
    }
    if (item.title === 'Unpaid invoices' && billing) return { ...item, value: billing.unpaidInvoices, detail: `${formatCurrency(billing.billed)} billed · ${formatCurrency(billing.collected)} collected` };
    if (item.title === 'Low stock' && lowStock !== null) return { ...item, value: lowStock, detail: 'Items at or below their reorder level.' };
    return item;
  });

  return (
    <>
      <Head><title>Overview | WOODYZ Operations</title></Head>
      <AdminLayout activeTab="overview">
        <header className="mb-8 flex flex-wrap items-end justify-between gap-4">
          <div><p className="text-xs font-bold uppercase tracking-[0.18em] text-slate-400">Business overview</p><h1 className="mt-2 text-3xl font-extrabold tracking-tight sm:text-4xl">Good work starts with a clear view.</h1><p className="mt-2 text-sm text-slate-500">Operational indicators available to your role.</p></div>
          <button type="button" onClick={load} disabled={loading} className="rounded-xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-bold hover:bg-slate-50 disabled:opacity-50">{loading ? 'Refreshing…' : 'Refresh'}</button>
        </header>
        {error && <div role="alert" className="mb-5 rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm font-semibold text-red-800">{error}</div>}
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          {metrics.map((metric) => <Link key={metric.title} href={metric.href} className="rounded-2xl border border-slate-200 bg-white p-5 text-inherit no-underline shadow-sm transition hover:-translate-y-0.5 hover:border-slate-300 hover:shadow-md">
            <p className="text-sm font-bold text-slate-500">{metric.title}</p>
            <p className="mt-4 text-3xl font-extrabold tracking-tight">{metric.computed && loading ? '…' : metric.value}</p>
            <p className="mt-2 min-h-10 text-sm leading-relaxed text-slate-500">{metric.detail}</p>
            <span className="mt-4 inline-flex items-center gap-1 text-xs font-bold text-slate-700">Open records <span aria-hidden="true">→</span></span>
          </Link>)}
        </div>
        <section className="mt-8 rounded-2xl border border-slate-200 bg-white p-5">
          <div className="flex items-start gap-3"><span className="rounded-xl bg-amber-50 p-2 text-amber-700"><iconify-icon icon="ph:info-bold" class="text-xl" /></span><div><h2 className="font-bold">Metrics with clear boundaries</h2><p className="mt-1 max-w-3xl text-sm leading-relaxed text-slate-500">Sales periods, pending-order totals, invoice balances, and stock levels remain unavailable until their corresponding date, payment, and inventory workflows are implemented. The dashboard does not estimate or substitute those values.</p></div></div>
          <p className="mt-4 text-xs text-slate-400">Displayed currency: {formatCurrency(0).replace(/[\d.,\s]/g, '')} · Timezone: Asia/Kolkata. Overdue invoice dates are not captured.</p>
        </section>
      </AdminLayout>
    </>
  );
}
