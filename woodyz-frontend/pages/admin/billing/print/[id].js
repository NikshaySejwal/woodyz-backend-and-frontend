import { useEffect, useState } from 'react';
import Head from 'next/head';
import Link from 'next/link';
import { useRouter } from 'next/router';
import AdminLayout from '../../../../components/admin/AdminLayout';
import { useAuthGuard } from '../../../../hooks/useAuthGuard';
import api from '../../../../lib/api';
import { formatCurrency } from '../../../../lib/currency';

export default function BillingInvoicePrintPage() {
  const { isReady } = useAuthGuard({ requiredRole: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'], redirectTo: '/' });
  const router = useRouter();
  const [invoice, setInvoice] = useState(null);
  const [error, setError] = useState('');

  useEffect(() => {
    if (!isReady || !router.query.id) return;
    api.get(`/api/admin/billing/invoices/${router.query.id}`)
      .then(({ data }) => setInvoice(data))
      .catch((requestError) => setError(requestError.response?.status === 404 ? 'Invoice not found.' : requestError.response?.data?.error || 'Invoice could not be loaded.'));
  }, [isReady, router.query.id]);

  return <>
    <Head><title>{invoice?.invoiceNumber || 'GST Invoice'} | WOODYZ</title></Head>
    <AdminLayout activeTab="billing">
      <div className="mb-5 flex items-center justify-between print:hidden"><Link href="/admin/billing" className="text-sm font-bold text-slate-600 no-underline">← Back to billing</Link><button type="button" onClick={() => window.print()} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">Print invoice</button></div>
      {error ? <div role="alert" className="rounded-xl border border-red-200 bg-red-50 p-5 text-sm text-red-800">{error}</div>
        : invoice ? <article id="billing-print" className="billing-print mx-auto max-w-4xl rounded-2xl border border-slate-200 bg-white p-6 shadow-sm sm:p-10 print:max-w-none print:border-0 print:p-0 print:shadow-none">
          <header className="flex flex-col justify-between gap-5 border-b border-slate-300 pb-6 sm:flex-row">
            <div><h1 className="text-2xl font-extrabold">{invoice.companyName}</h1><p className="mt-1 whitespace-pre-line text-sm text-slate-600">{invoice.companyBillingAddress}</p><p className="mt-1 text-sm font-semibold">GSTIN: {invoice.companyGstin || 'Not configured'}</p><p className="text-sm">State code: {invoice.companyStateCode || '—'}</p></div>
            <div className="sm:text-right"><p className="text-xs font-bold uppercase tracking-widest text-slate-500">Tax invoice · operational record</p><p className="mt-2 text-2xl font-extrabold">{invoice.invoiceNumber}</p><p className="mt-1 text-sm">Date: {invoice.invoiceDate || '—'}</p><p className="text-sm">Status: {invoice.status}</p></div>
          </header>
          <section className="grid gap-6 border-b border-slate-200 py-6 sm:grid-cols-2">
            <div><p className="text-xs font-bold uppercase tracking-wider text-slate-500">Bill to</p><p className="mt-2 font-bold">{invoice.customerName}</p>{invoice.customerGstin && <p className="text-sm">GSTIN: {invoice.customerGstin}</p>}<p className="whitespace-pre-line text-sm text-slate-600">{invoice.billingAddress || '—'}</p><p className="text-sm text-slate-600">State code: {invoice.customerStateCode || '—'}</p></div>
            <div><p className="text-xs font-bold uppercase tracking-wider text-slate-500">Ship to</p><p className="mt-2 font-bold">{invoice.customerName}</p><p className="whitespace-pre-line text-sm text-slate-600">{invoice.shippingAddress || invoice.billingAddress || '—'}</p></div>
          </section>
          <div className="overflow-x-auto"><table className="w-full min-w-[720px] text-left text-xs sm:text-sm"><thead className="border-b border-slate-300 text-[10px] uppercase tracking-wide text-slate-500"><tr><th className="py-3">Description</th><th className="py-3">HSN/SAC</th><th className="py-3 text-right">Qty</th><th className="py-3 text-right">Rate</th><th className="py-3 text-right">Discount</th><th className="py-3 text-right">Taxable</th><th className="py-3 text-right">GST</th></tr></thead><tbody className="divide-y divide-slate-100">{(invoice.lineItems || []).map((line, index) => <tr key={index}><td className="py-3 font-medium">{line.description}</td><td className="py-3">{line.hsnSac || '—'}</td><td className="py-3 text-right">{line.quantity}</td><td className="py-3 text-right">{formatCurrency(line.unitPrice ?? line.rate ?? 0)}</td><td className="py-3 text-right">{formatCurrency(line.discountAmount || 0)}</td><td className="py-3 text-right">{formatCurrency(line.taxableAmount ?? line.amount ?? 0)}</td><td className="py-3 text-right">{line.taxRatePercent ?? line.gstRate ?? 0}%</td></tr>)}</tbody></table></div>
          <section className="mt-6 grid gap-8 sm:grid-cols-2">
            <div><h2 className="mb-2 text-sm font-bold">GST tax breakup</h2><table className="w-full text-sm"><tbody><tr><td className="py-1">Taxable amount</td><td className="text-right">{formatCurrency((invoice.subtotal || 0) - (invoice.discountTotal || 0))}</td></tr><tr><td className="py-1">CGST</td><td className="text-right">{formatCurrency(invoice.cgst || 0)}</td></tr><tr><td className="py-1">SGST</td><td className="text-right">{formatCurrency(invoice.sgst || 0)}</td></tr><tr><td className="py-1">IGST</td><td className="text-right">{formatCurrency(invoice.igst || 0)}</td></tr></tbody></table></div>
            <div className="space-y-2 border-t border-slate-300 pt-3 text-sm sm:border-t-0"><div className="flex justify-between"><span>Subtotal</span><span>{formatCurrency(invoice.subtotal)}</span></div><div className="flex justify-between"><span>Discount</span><span>{formatCurrency(invoice.discountTotal || 0)}</span></div><div className="flex justify-between"><span>Total tax</span><span>{formatCurrency((invoice.cgst || 0) + (invoice.sgst || 0) + (invoice.igst || 0))}</span></div><div className="flex justify-between border-t border-slate-300 pt-3 text-lg font-extrabold"><span>Grand total (INR)</span><span>{formatCurrency(invoice.total)}</span></div><div className="flex justify-between"><span>Paid</span><span>{formatCurrency(invoice.amountPaid || 0)}</span></div><div className="flex justify-between font-bold"><span>Balance due</span><span>{formatCurrency(invoice.balanceDue ?? invoice.total)}</span></div></div>
          </section>
          <footer className="mt-10 border-t border-slate-200 pt-4 text-xs leading-relaxed text-slate-500">This document contains operational records generated by WOODYZ. Figures and tax details are for operational reference and require review by the company’s accounting professional before statutory use.</footer>
        </article> : <div className="rounded-xl border border-slate-200 bg-white p-8 text-sm text-slate-500">Loading invoice…</div>}
      <style jsx global>{`
        @media print {
          @page { margin: 14mm; }
          body * { visibility: hidden !important; }
          #billing-print, #billing-print * { visibility: visible !important; }
          #billing-print { position: absolute; inset: 0 auto auto 0; width: 100%; max-width: none; }
        }
      `}</style>
    </AdminLayout>
  </>;
}
