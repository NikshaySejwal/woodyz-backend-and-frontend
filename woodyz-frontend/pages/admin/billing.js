import { useCallback, useEffect, useMemo, useState } from 'react';
import Head from 'next/head';
import { useRouter } from 'next/router';
import AdminLayout from '../../components/admin/AdminLayout';
import DataTable from '../../components/admin/DataTable';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import api from '../../lib/api';
import { formatCurrency } from '../../lib/currency';

const TABS = ['Invoices', 'Estimates', 'Parties', 'Payments & Expenses'];
const GST_RATES = [0, 5, 12, 18, 28];
const METHODS = ['UPI', 'BANK_TRANSFER', 'CASH', 'CARD', 'GATEWAY'];
const todayIndia = () => new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date());
const blankLine = () => ({ description: '', hsnSac: '', quantity: '1', unitPrice: '0', discountAmount: '0', taxRatePercent: '18' });
const blankInvoice = () => ({ partyId: '', orderId: '', jobId: '', invoiceDate: todayIndia(), lines: [blankLine()] });
const blankParty = () => ({ partyType: 'CUSTOMER', name: '', businessName: '', phone: '', email: '', gstin: '', billingAddress: '', shippingAddress: '', stateCode: '', openingBalance: '0', notes: '' });
const blankExpense = () => ({ expenseDate: todayIndia(), category: '', supplierId: '', amount: '', gstAmount: '0', paymentMethod: 'BANK_TRANSFER', referenceNo: '', notes: '' });

function Field({ label, children }) {
  return <label className="block text-sm font-semibold text-slate-700">{label}{children}</label>;
}

function Modal({ title, onClose, children }) {
  return <div className="fixed inset-0 z-[70] flex items-center justify-center bg-slate-950/40 p-4">
    <section role="dialog" aria-modal="true" aria-label={title} className="max-h-[92vh] w-full max-w-3xl overflow-y-auto rounded-2xl bg-white p-6 shadow-2xl">
      <div className="mb-5 flex items-center justify-between"><h2 className="text-xl font-extrabold">{title}</h2><button type="button" onClick={onClose} aria-label="Close dialog" className="rounded-lg px-3 py-1 text-slate-500 hover:bg-slate-100">✕</button></div>
      {children}
    </section>
  </div>;
}

export default function AdminBilling() {
  const { isReady, user } = useAuthGuard({ requiredRole: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'], redirectTo: '/' });
  const router = useRouter();
  const [tab, setTab] = useState(TABS[0]);
  const [invoices, setInvoices] = useState([]);
  const [estimates, setEstimates] = useState([]);
  const [parties, setParties] = useState([]);
  const [payments, setPayments] = useState([]);
  const [expenses, setExpenses] = useState([]);
  const [summary, setSummary] = useState({ billed: 0, collected: 0, unpaidInvoices: 0 });
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [modal, setModal] = useState('');
  const [invoiceDraft, setInvoiceDraft] = useState(blankInvoice);
  const [preview, setPreview] = useState(null);
  const [previewError, setPreviewError] = useState('');
  const [paymentInvoice, setPaymentInvoice] = useState(null);
  const [conversionEstimate, setConversionEstimate] = useState(null);
  const [conversionPartyId, setConversionPartyId] = useState('');
  const [paymentDraft, setPaymentDraft] = useState({ paymentDate: todayIndia(), amount: '', method: 'UPI', referenceNo: '', notes: '' });
  const [partyDraft, setPartyDraft] = useState(blankParty);
  const [partyId, setPartyId] = useState(null);
  const [partyDuplicates, setPartyDuplicates] = useState([]);
  const [partyDuplicateError, setPartyDuplicateError] = useState('');
  const [partyFilter, setPartyFilter] = useState('');
  const [expenseDraft, setExpenseDraft] = useState(blankExpense);
  const canEdit = ['ADMIN', 'SUPER_ADMIN', 'FINANCE'].includes(user?.role);

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const [invoiceResponse, summaryResponse, partyResponse, paymentResponse, expenseResponse, estimateResponse] = await Promise.all([
        api.get('/api/admin/billing/invoices'),
        api.get('/api/admin/billing/summary'),
        api.get('/api/admin/parties', { params: { type: 'CUSTOMER' } }),
        api.get('/api/admin/billing/payments'),
        api.get('/api/admin/billing/expenses'),
        api.get('/api/admin/manufacturing/estimates'),
      ]);
      setInvoices(invoiceResponse.data);
      setSummary(summaryResponse.data);
      setParties(partyResponse.data);
      setPayments(paymentResponse.data);
      setExpenses(expenseResponse.data);
      setEstimates(estimateResponse.data);
    } catch (requestError) {
      setError(requestError.response?.data?.error || 'Billing records could not be loaded. Try again.');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { if (isReady) load(); }, [isReady, load]);

  useEffect(() => {
    if (modal !== 'invoice' || !invoiceDraft.partyId) {
      setPreview(null);
      setPreviewError('');
      return undefined;
    }
    let active = true;
    const timer = window.setTimeout(() => {
      const payload = {
        ...invoiceDraft,
        partyId: Number(invoiceDraft.partyId),
        orderId: invoiceDraft.orderId ? Number(invoiceDraft.orderId) : null,
        jobId: invoiceDraft.jobId ? Number(invoiceDraft.jobId) : null,
        lines: invoiceDraft.lines.map((line) => ({
          ...line,
          quantity: Number(line.quantity),
          unitPrice: Number(line.unitPrice),
          discountAmount: Number(line.discountAmount),
          taxRatePercent: Number(line.taxRatePercent),
        })),
      };
      api.post('/api/admin/billing/preview', payload)
        .then(({ data }) => { if (active) { setPreview(data); setPreviewError(''); } })
        .catch((requestError) => { if (active) { setPreview(null); setPreviewError(requestError.response?.data?.error || 'Tax preview unavailable until the invoice details are valid.'); } });
    }, 350);
    return () => { active = false; window.clearTimeout(timer); };
  }, [modal, invoiceDraft]);

  useEffect(() => {
    if (modal !== 'party') return undefined;
    const timer = window.setTimeout(async () => {
      try {
        const { data } = await api.get('/api/admin/parties/duplicate-check', { params: { phone: partyDraft.phone || undefined, email: partyDraft.email || undefined, excludeId: partyId || undefined } });
        setPartyDuplicates(data);
      } catch (requestError) {
        setPartyDuplicates([]);
        setPartyDuplicateError(requestError.response?.data?.error || 'Duplicate-check service is unavailable.');
      }
    }, 300);
    return () => window.clearTimeout(timer);
  }, [modal, partyDraft.phone, partyDraft.email, partyId]);

  async function createDraft(event) {
    event.preventDefault();
    try {
      const payload = { ...invoiceDraft, partyId: Number(invoiceDraft.partyId), orderId: invoiceDraft.orderId ? Number(invoiceDraft.orderId) : null, jobId: invoiceDraft.jobId ? Number(invoiceDraft.jobId) : null, lines: invoiceDraft.lines.map((line) => ({ ...line, quantity: Number(line.quantity), unitPrice: Number(line.unitPrice), discountAmount: Number(line.discountAmount), taxRatePercent: Number(line.taxRatePercent) })) };
      await api.post('/api/admin/billing/invoices', payload);
      setModal('');
      setInvoiceDraft(blankInvoice());
      setNotice('Draft invoice created. Review and issue it when ready.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Draft invoice could not be saved.');
    }
  }

  async function issueInvoice(invoice) {
    try {
      await api.post(`/api/admin/billing/invoices/${invoice.id}/issue`);
      setNotice(`${invoice.invoiceNumber} issued.`);
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Invoice could not be issued.');
    }
  }

  async function recordPayment(event) {
    event.preventDefault();
    try {
      await api.post(`/api/admin/billing/invoices/${paymentInvoice.id}/payments`, { ...paymentDraft, amount: Number(paymentDraft.amount) });
      setModal('');
      setPaymentInvoice(null);
      setPaymentDraft({ paymentDate: todayIndia(), amount: '', method: 'UPI', referenceNo: '', notes: '' });
      setNotice('Payment recorded and invoice balance updated.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Payment could not be recorded.');
    }
  }

  async function saveParty(event) {
    event.preventDefault();
    try {
      const payload = { ...partyDraft, openingBalance: Number(partyDraft.openingBalance), stateCode: partyDraft.stateCode || null };
      if (partyId) await api.put(`/api/admin/parties/${partyId}`, payload);
      else await api.post('/api/admin/parties', payload);
      setModal('');
      setPartyId(null);
      setPartyDraft(blankParty());
      setPartyDuplicates([]);
      setNotice('Party saved.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Party could not be saved.');
    }
  }

  async function deleteParty(party) {
    if (!window.confirm(`Delete ${party.name}? Linked records cannot be deleted.`)) return;
    try {
      await api.delete(`/api/admin/parties/${party.id}`);
      setNotice('Party deleted.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Party could not be deleted.');
    }
  }

  async function createExpense(event) {
    event.preventDefault();
    try {
      await api.post('/api/admin/billing/expenses', { ...expenseDraft, supplierId: expenseDraft.supplierId ? Number(expenseDraft.supplierId) : null, amount: Number(expenseDraft.amount), gstAmount: Number(expenseDraft.gstAmount) });
      setModal('');
      setExpenseDraft(blankExpense());
      setNotice('Expense recorded.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Expense could not be recorded.');
    }
  }

  async function convertEstimate(event) {
    event.preventDefault();
    try {
      const { data } = await api.post(`/api/admin/billing/estimates/${conversionEstimate.id}/convert-to-invoice`, { partyId: Number(conversionPartyId) });
      setModal('');
      setConversionEstimate(null);
      setConversionPartyId('');
      setNotice('Draft invoice created from estimate. Review and issue it when ready.');
      await load();
      router.push(`/admin/billing/print/${data.id}`);
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Estimate could not be converted to a draft invoice.');
    }
  }

  const invoiceColumns = [
    { key: 'invoiceNumber', label: 'Invoice', render: (invoice) => <><p className="font-bold">{invoice.invoiceNumber}</p><p className="text-xs text-slate-400">{invoice.customerName}</p></> },
    { key: 'invoiceDate', label: 'Date' },
    { key: 'status', label: 'Status' },
    { key: 'total', label: 'Billed', render: (invoice) => formatCurrency(invoice.total) },
    { key: 'amountPaid', label: 'Collected', render: (invoice) => formatCurrency(invoice.amountPaid || 0) },
    { key: 'balanceDue', label: 'Balance', render: (invoice) => formatCurrency(invoice.balanceDue ?? invoice.total) },
    { key: 'actions', label: 'Actions', sortable: false, render: (invoice) => <div className="flex flex-wrap gap-3"><a href={`/admin/billing/print/${invoice.id}`} className="font-bold text-blue-700">Print</a>{canEdit && invoice.status === 'DRAFT' && <button type="button" onClick={() => issueInvoice(invoice)} className="font-bold text-emerald-700">Issue</button>}{canEdit && ['ISSUED', 'PARTIALLY_PAID'].includes(invoice.status) && <button type="button" onClick={() => { setPaymentInvoice(invoice); setPaymentDraft({ paymentDate: new Date().toISOString().slice(0, 10), amount: String(invoice.balanceDue), method: 'UPI', referenceNo: '', notes: '' }); setModal('payment'); }} className="font-bold text-slate-800">Record payment</button>}</div> },
  ];
  const visibleInvoices = useMemo(() => invoices.filter((invoice) => !partyFilter || String(invoice.partyId) === partyFilter), [invoices, partyFilter]);
  const estimateColumns = [
    { key: 'estimateNumber', label: 'Estimate' },
    { key: 'customerName', label: 'Customer' },
    { key: 'status', label: 'Status' },
    { key: 'total', label: 'Total', render: (estimate) => formatCurrency(estimate.total) },
    { key: 'actions', label: 'Action', sortable: false, render: (estimate) => ['ACCEPTED', 'CONVERTED_TO_JOB'].includes(estimate.status) && canEdit ? <button type="button" onClick={() => { setConversionEstimate(estimate); setConversionPartyId(''); setModal('convert-estimate'); }} className="font-bold text-blue-700">Convert to invoice</button> : '—' },
  ];
  const partyColumns = [
    { key: 'name', label: 'Party', render: (party) => <><p className="font-bold">{party.businessName || party.name}</p><p className="text-xs text-slate-400">{party.partyType} · {party.phone || party.email}</p></> },
    { key: 'gstin', label: 'GSTIN' },
    { key: 'stateCode', label: 'State code' },
    { key: 'receivableBalance', label: 'Receivable', render: (party) => formatCurrency(party.receivableBalance ?? party.openingBalance) },
    { key: 'payableBalance', label: 'Payable', render: (party) => formatCurrency(party.payableBalance ?? party.openingBalance) },
    { key: 'linkedDocuments', label: 'Linked documents', sortable: false, render: (party) => <button type="button" onClick={() => { setPartyFilter(String(party.id)); setTab('Invoices'); }} className="font-semibold text-blue-700">{invoices.filter((invoice) => invoice.partyId === party.id).length} invoices</button> },
    { key: 'actions', label: 'Actions', sortable: false, render: (party) => canEdit && <div className="flex gap-3"><button type="button" onClick={() => { setPartyId(party.id); setPartyDraft({ ...party, openingBalance: String(party.openingBalance) }); setModal('party'); }} className="font-bold text-slate-700">Edit</button><button type="button" onClick={() => deleteParty(party)} className="font-bold text-red-700">Delete</button></div> },
  ];
  const paymentColumns = [
    { key: 'paymentDate', label: 'Date' },
    { key: 'invoiceId', label: 'Invoice', render: (payment) => invoices.find((invoice) => invoice.id === payment.invoiceId)?.invoiceNumber || `Invoice ${payment.invoiceId}` },
    { key: 'method', label: 'Method' },
    { key: 'amount', label: 'Amount', render: (payment) => formatCurrency(payment.amount) },
    { key: 'referenceNo', label: 'Reference' },
  ];
  const expenseColumns = [
    { key: 'expenseDate', label: 'Date' },
    { key: 'category', label: 'Category' },
    { key: 'amount', label: 'Amount', render: (expense) => formatCurrency(expense.amount) },
    { key: 'gstAmount', label: 'GST', render: (expense) => formatCurrency(expense.gstAmount) },
    { key: 'paymentMethod', label: 'Paid by' },
    { key: 'referenceNo', label: 'Reference' },
  ];
  const suppliers = useMemo(() => parties.filter((party) => ['SUPPLIER', 'BOTH'].includes(party.partyType)), [parties]);

  return <>
    <Head><title>Billing | WOODYZ</title></Head>
    <AdminLayout activeTab="billing">
      <header className="mb-7 flex flex-wrap items-end justify-between gap-4"><div><p className="text-xs font-bold uppercase tracking-[0.18em] text-slate-400">Billing & GST records</p><h1 className="mt-2 text-3xl font-extrabold">Invoices, parties and payments</h1><p className="mt-2 text-sm text-slate-500">Operational records only; have tax treatment reviewed by your accountant.</p></div><div className="flex gap-2">{canEdit && tab === 'Invoices' && <button type="button" onClick={() => { setInvoiceDraft(blankInvoice()); setModal('invoice'); }} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Draft invoice</button>}{canEdit && tab === 'Parties' && <button type="button" onClick={() => { setPartyId(null); setPartyDraft(blankParty()); setModal('party'); }} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Add party</button>}{canEdit && tab === 'Payments & Expenses' && <button type="button" onClick={() => setModal('expense')} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Record expense</button>}<button type="button" onClick={load} disabled={loading} className="rounded-xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-bold">Refresh</button></div></header>
      {error && <div role="alert" className="mb-4 rounded-xl border border-red-200 bg-red-50 p-4 text-sm text-red-800">{error}<button type="button" onClick={load} className="ml-3 font-bold underline">Retry</button></div>}
      {notice && <p role="status" className="mb-4 rounded-xl bg-emerald-50 p-3 text-sm font-semibold text-emerald-800">{notice}</p>}
      <div className="mb-5 grid gap-3 sm:grid-cols-3">{[['Billed', formatCurrency(summary.billed)], ['Collected', formatCurrency(summary.collected)], ['Unpaid invoices', summary.unpaidInvoices]].map(([label, value]) => <div key={label} className="rounded-2xl border border-slate-200 bg-white p-4"><p className="text-xs font-bold uppercase tracking-wider text-slate-400">{label}</p><p className="mt-2 text-2xl font-extrabold">{value}</p></div>)}</div>
      <p className="mb-4 text-xs text-slate-500">Overdue status is not inferred because invoice due dates are not captured.</p>
      <div className="mb-5 flex flex-wrap gap-2 border-b border-slate-200">{TABS.map((name) => <button key={name} type="button" onClick={() => setTab(name)} className={`border-b-2 px-4 py-3 text-sm font-bold ${tab === name ? 'border-slate-900 text-slate-900' : 'border-transparent text-slate-500'}`}>{name}</button>)}</div>
      {tab === 'Invoices' && <>{partyFilter && <div className="mb-3 text-sm text-slate-600">Filtered invoices for {parties.find((party) => String(party.id) === partyFilter)?.businessName || parties.find((party) => String(party.id) === partyFilter)?.name}<button type="button" onClick={() => setPartyFilter('')} className="ml-3 font-bold text-blue-700">Clear</button></div>}<DataTable rows={visibleInvoices} loading={loading} columns={invoiceColumns} emptyMessage="Draft an invoice or convert an accepted estimate." /></>}
      {tab === 'Estimates' && <DataTable rows={estimates} loading={loading} columns={estimateColumns} emptyMessage="Manufacturing estimates will appear here." />}
      {tab === 'Parties' && <><div className="mb-3 flex flex-wrap gap-2 text-xs text-slate-500"><span>Customers, suppliers and both</span><span>·</span><span>Duplicate phone/email matches are warned when editing</span></div><DataTable rows={parties} loading={loading} columns={partyColumns} emptyMessage="Add a customer or supplier party." /></>}
      {tab === 'Payments & Expenses' && <div className="space-y-6"><section><h2 className="mb-3 text-lg font-bold">Payments</h2><DataTable rows={payments} loading={loading} columns={paymentColumns} emptyMessage="Recorded invoice payments will appear here." /></section><section><h2 className="mb-3 text-lg font-bold">Expenses</h2><DataTable rows={expenses} loading={loading} columns={expenseColumns} emptyMessage="Record business expenses to keep an operational ledger." /></section></div>}
    </AdminLayout>
    {modal === 'invoice' && <Modal title="Create draft invoice" onClose={() => setModal('')}><form onSubmit={createDraft} className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-3"><Field label="Bill to"><select required value={invoiceDraft.partyId} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, partyId: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option value="">Select customer</option>{parties.filter((party) => ['CUSTOMER', 'BOTH'].includes(party.partyType)).map((party) => <option key={party.id} value={party.id}>{party.businessName || party.name}</option>)}</select></Field><Field label="Invoice date"><input type="date" required value={invoiceDraft.invoiceDate} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, invoiceDate: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Order ID (optional)"><input type="number" min="1" value={invoiceDraft.orderId} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, orderId: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field></div>
      {invoiceDraft.lines.map((line, index) => <div key={index} className="grid gap-3 rounded-xl border border-slate-200 p-3 sm:grid-cols-3"><Field label="Description"><input required value={line.description} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, description: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="HSN/SAC"><input maxLength={8} value={line.hsnSac} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, hsnSac: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="GST rate"><select value={line.taxRatePercent} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, taxRatePercent: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2">{GST_RATES.map((rate) => <option key={rate}>{rate}</option>)}</select></Field><Field label="Quantity"><input type="number" min="0.0001" step="0.0001" required value={line.quantity} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, quantity: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Unit price (₹)"><input type="number" min="0" step="0.01" required value={line.unitPrice} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, unitPrice: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Line discount (₹)"><input type="number" min="0" step="0.01" required value={line.discountAmount} onChange={(e) => setInvoiceDraft({ ...invoiceDraft, lines: invoiceDraft.lines.map((item, i) => i === index ? { ...item, discountAmount: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field></div>)}
      <button type="button" onClick={() => setInvoiceDraft({ ...invoiceDraft, lines: [...invoiceDraft.lines, blankLine()] })} className="text-sm font-bold text-blue-700">+ Add line item</button>
      {preview && <section className="rounded-xl bg-slate-50 p-4 text-sm"><div className="grid gap-2 sm:grid-cols-2"><p>Tax mode: <strong>{preview.taxMode === 'IGST' ? 'Inter-state · IGST' : 'Intra-state · CGST + SGST'}</strong></p><p>Subtotal: <strong>{formatCurrency(preview.subtotal)}</strong></p><p>Discount: <strong>{formatCurrency(preview.discountTotal)}</strong></p><p>CGST: <strong>{formatCurrency(preview.cgst)}</strong></p><p>SGST: <strong>{formatCurrency(preview.sgst)}</strong></p><p>IGST: <strong>{formatCurrency(preview.igst)}</strong></p><p className="sm:col-span-2 text-lg font-extrabold">Total: {formatCurrency(preview.grandTotal)}</p></div><p className="mt-2 text-xs text-slate-500">Tax amounts are calculated by the server and recalculated at save/issue.</p></section>}
      {previewError && <p role="status" className="text-xs text-amber-700">{previewError}</p>}
      <div className="flex justify-end"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save draft invoice</button></div>
    </form></Modal>}
    {modal === 'convert-estimate' && conversionEstimate && <Modal title={`Convert ${conversionEstimate.estimateNumber} to invoice`} onClose={() => { setModal(''); setConversionEstimate(null); }}><form onSubmit={convertEstimate} className="space-y-4">
      <p className="text-sm text-slate-600">Choose the customer party so the invoice uses its GST state and billing details. Tax is recalculated by the server.</p>
      <Field label="Bill to"><select required value={conversionPartyId} onChange={(event) => setConversionPartyId(event.target.value)} className="mt-1 w-full rounded-lg border p-2"><option value="">Select customer</option>{parties.filter((party) => ['CUSTOMER', 'BOTH'].includes(party.partyType)).map((party) => <option key={party.id} value={party.id}>{party.businessName || party.name}{party.gstin ? ` · ${party.gstin}` : ''}</option>)}</select></Field>
      <div className="flex justify-end gap-2"><button type="button" onClick={() => { setModal(''); setConversionEstimate(null); }} className="rounded-lg border px-4 py-2">Cancel</button><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Create draft invoice</button></div>
    </form></Modal>}
    {modal === 'payment' && paymentInvoice && <Modal title={`Record payment · ${paymentInvoice.invoiceNumber}`} onClose={() => setModal('')}><form onSubmit={recordPayment} className="grid gap-4 sm:grid-cols-2">
      <Field label={`Amount (balance ${formatCurrency(paymentInvoice.balanceDue)})`}><input required type="number" min="0.01" max={paymentInvoice.balanceDue} step="0.01" value={paymentDraft.amount} onChange={(e) => setPaymentDraft({ ...paymentDraft, amount: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Payment date"><input type="date" required value={paymentDraft.paymentDate} onChange={(e) => setPaymentDraft({ ...paymentDraft, paymentDate: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Method"><select value={paymentDraft.method} onChange={(e) => setPaymentDraft({ ...paymentDraft, method: e.target.value })} className="mt-1 w-full rounded-lg border p-2">{METHODS.map((method) => <option key={method}>{method}</option>)}</select></Field><Field label="Reference number"><input value={paymentDraft.referenceNo} onChange={(e) => setPaymentDraft({ ...paymentDraft, referenceNo: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Notes"><input value={paymentDraft.notes} onChange={(e) => setPaymentDraft({ ...paymentDraft, notes: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><div className="flex items-end justify-end"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Record payment</button></div>
    </form></Modal>}
    {modal === 'party' && <Modal title={partyId ? 'Edit party' : 'Add party'} onClose={() => setModal('')}><form onSubmit={saveParty} className="grid gap-4 sm:grid-cols-2">
      <Field label="Type"><select value={partyDraft.partyType} onChange={(e) => setPartyDraft({ ...partyDraft, partyType: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option>CUSTOMER</option><option>SUPPLIER</option><option>BOTH</option></select></Field><Field label="Contact name"><input required value={partyDraft.name} onChange={(e) => setPartyDraft({ ...partyDraft, name: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Business name"><input value={partyDraft.businessName || ''} onChange={(e) => setPartyDraft({ ...partyDraft, businessName: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Phone"><input value={partyDraft.phone || ''} onChange={(e) => setPartyDraft({ ...partyDraft, phone: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Email"><input type="email" value={partyDraft.email || ''} onChange={(e) => setPartyDraft({ ...partyDraft, email: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="GSTIN"><input maxLength={15} value={partyDraft.gstin || ''} onChange={(e) => setPartyDraft({ ...partyDraft, gstin: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="GST state code"><input required maxLength={2} pattern="[0-9]{2}" value={partyDraft.stateCode || ''} onChange={(e) => setPartyDraft({ ...partyDraft, stateCode: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Opening balance (₹)"><input type="number" step="0.01" value={partyDraft.openingBalance} onChange={(e) => setPartyDraft({ ...partyDraft, openingBalance: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Billing address"><textarea value={partyDraft.billingAddress || ''} onChange={(e) => setPartyDraft({ ...partyDraft, billingAddress: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Shipping address"><textarea value={partyDraft.shippingAddress || ''} onChange={(e) => setPartyDraft({ ...partyDraft, shippingAddress: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      {partyDuplicates.length > 0 && <div role="status" className="rounded-lg bg-amber-50 p-3 text-sm text-amber-800 sm:col-span-2"><strong>Possible duplicate party:</strong> {partyDuplicates.map((party) => party.businessName || party.name).join(', ')}. Please confirm before saving.</div>}
      {partyDuplicateError && <p role="status" className="text-sm text-amber-700 sm:col-span-2">{partyDuplicateError}</p>}
      <div className="flex justify-end gap-2 sm:col-span-2"><button type="button" onClick={() => setModal('')} className="rounded-lg border px-4 py-2">Cancel</button><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save party</button></div>
    </form></Modal>}
    {modal === 'expense' && <Modal title="Record business expense" onClose={() => setModal('')}><form onSubmit={createExpense} className="grid gap-4 sm:grid-cols-2">
      <Field label="Date"><input type="date" required value={expenseDraft.expenseDate} onChange={(e) => setExpenseDraft({ ...expenseDraft, expenseDate: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Category"><input required value={expenseDraft.category} onChange={(e) => setExpenseDraft({ ...expenseDraft, category: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Supplier (optional)"><select value={expenseDraft.supplierId} onChange={(e) => setExpenseDraft({ ...expenseDraft, supplierId: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option value="">None</option>{suppliers.map((supplier) => <option key={supplier.id} value={supplier.id}>{supplier.businessName || supplier.name}</option>)}</select></Field><Field label="Amount (₹)"><input type="number" min="0.01" step="0.01" required value={expenseDraft.amount} onChange={(e) => setExpenseDraft({ ...expenseDraft, amount: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="GST amount (₹)"><input type="number" min="0" step="0.01" required value={expenseDraft.gstAmount} onChange={(e) => setExpenseDraft({ ...expenseDraft, gstAmount: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Payment method"><select value={expenseDraft.paymentMethod} onChange={(e) => setExpenseDraft({ ...expenseDraft, paymentMethod: e.target.value })} className="mt-1 w-full rounded-lg border p-2">{METHODS.map((method) => <option key={method}>{method}</option>)}</select></Field>
      <Field label="Reference"><input value={expenseDraft.referenceNo} onChange={(e) => setExpenseDraft({ ...expenseDraft, referenceNo: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Notes"><input value={expenseDraft.notes} onChange={(e) => setExpenseDraft({ ...expenseDraft, notes: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <div className="flex justify-end sm:col-span-2"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save expense</button></div>
    </form></Modal>}
  </>;
}

// Force SSR so Amplify Gen 3's Next.js adapter does not emit an extensionless
// static file at .amplify/static/admin/billing that collides with /admin/billing/print/[id].
export async function getServerSideProps() {
  return { props: {} };
}
