import Head from 'next/head';
import Link from 'next/link';
import { useRouter } from 'next/router';
import AdminLayout from '../../components/admin/AdminLayout';

const MODULES = {
  sales: { title: 'Sales & Orders', phase: 'Phase 1 foundation', detail: 'The current storefront and checkout remain the source of truth. A dedicated admin order list with status filters is not enabled in this release.' },
  customers: { title: 'Customers & Leads', phase: 'Phase 2 workflow', detail: 'Manufacturing inquiries and follow-ups are available in the Manufacturing workspace. A unified customer and lead directory is not enabled yet.' },
  billing: { title: 'Billing', phase: 'Phase 4', detail: 'Manufacturing estimates can be converted into printable invoices. General billing, payment recording, and reconciliation are not enabled yet.' },
  inventory: { title: 'Inventory & Purchases', phase: 'Phase 3', detail: 'Product catalog management is available under Products. Raw-material inventory, stock movements, and purchase orders are not enabled yet.' },
  connections: { title: 'Connections', phase: 'Phase 5', detail: 'External connections have not been configured or verified. No integration is represented as connected.' },
};

export default function AdminModulePage() {
  const router = useRouter();
  const module = MODULES[router.query.section] || { title: 'Workspace', phase: '', detail: 'This section is not available.' };
  return (
    <>
      <Head><title>{module.title} | WOODYZ Operations</title></Head>
      <AdminLayout>
        <p className="text-xs font-bold uppercase tracking-[0.18em] text-slate-400">{module.phase}</p>
        <h1 className="mt-2 text-3xl font-extrabold tracking-tight">{module.title}</h1>
        {module.title === 'Connections' ? <div className="mt-6 grid max-w-4xl gap-4 sm:grid-cols-2">{['WhatsApp Business Platform', 'IndiaMART'].map((name) => <section key={name} className="rounded-2xl border border-slate-200 bg-white p-5"><div className="flex items-center justify-between gap-3"><h2 className="font-bold">{name}</h2><span className="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-bold text-slate-600">Not Connected</span></div><p className="mt-3 text-sm leading-relaxed text-slate-500">{module.detail}</p></section>)}</div>
          : <section className="mt-6 max-w-3xl rounded-2xl border border-slate-200 bg-white p-6"><p className="leading-relaxed text-slate-600">{module.detail}</p>{router.query.section === 'customers' && <Link href="/admin/manufacturing?tab=quotes" className="mt-5 inline-block rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-bold text-white no-underline">View manufacturing leads</Link>}{router.query.section === 'billing' && <Link href="/admin/manufacturing?tab=estimates" className="mt-5 inline-block rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-bold text-white no-underline">View estimates & invoices</Link>}{router.query.section === 'inventory' && <Link href="/admin" className="mt-5 inline-block rounded-lg bg-slate-900 px-4 py-2.5 text-sm font-bold text-white no-underline">Manage products</Link>}</section>}
      </AdminLayout>
    </>
  );
}
