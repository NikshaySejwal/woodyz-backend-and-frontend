import { useCallback, useEffect, useMemo, useState } from 'react';
import Head from 'next/head';
import { useRouter } from 'next/router';
import AdminLayout from '../../components/admin/AdminLayout';
import DataTable from '../../components/admin/DataTable';
import api from '../../lib/api';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import { formatCurrency } from '../../lib/currency';

const TABS = [
  { id: 'quotes', label: 'Quotes & Leads', roles: ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING', 'READ_ONLY'] },
  { id: 'catalog', label: 'Manufacturing Catalog', roles: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING'] },
  { id: 'estimates', label: 'Estimates & Invoices', roles: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'FINANCE', 'READ_ONLY'] },
  { id: 'jobs', label: 'Jobs', roles: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'INVENTORY', 'READ_ONLY'] },
  { id: 'content', label: 'Page Content', roles: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING'] },
];
const QUOTE_STATUSES = ['NEW', 'CONTACTED', 'QUALIFIED', 'ESTIMATE_SENT', 'WON', 'LOST'];
const ESTIMATE_STATUSES = ['DRAFT', 'SENT', 'ACCEPTED', 'DECLINED'];
const JOB_STATUSES = ['NOT_STARTED', 'IN_PRODUCTION', 'QC', 'READY', 'DELIVERED', 'CANCELLED'];

const blankEstimate = () => ({
  quoteId: '',
  customerName: '',
  customerGstin: '',
  expiryDate: '',
  taxMode: 'CGST_SGST',
  lineItems: [{ description: '', hsnSac: '', quantity: '1', rate: '0', gstRate: '18' }],
});

const blankCatalogItem = () => ({
  name: '',
  description: '',
  minOrderQuantity: '1',
  materials: '',
  basePriceMin: '',
  basePriceMax: '',
  leadTime: '',
  published: false,
});

function formatDate(value) {
  if (!value) return '—';
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleDateString('en-IN');
}

function StatusBadge({ value }) {
  return <span className="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-bold text-slate-700">{String(value || '').replaceAll('_', ' ')}</span>;
}

export default function AdminManufacturing() {
  const { isReady: authReady, user } = useAuthGuard({ requiredRole: 'ADMIN', redirectTo: '/' });
  const router = useRouter();
  const [tab, setTab] = useState('quotes');
  const [quotes, setQuotes] = useState([]);
  const [catalogItems, setCatalogItems] = useState([]);
  const [estimates, setEstimates] = useState([]);
  const [jobs, setJobs] = useState([]);
  const [invoices, setInvoices] = useState([]);
  const [content, setContent] = useState(null);
  const [published, setPublished] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [quoteEdit, setQuoteEdit] = useState(null);
  const [leadDraft, setLeadDraft] = useState({ name: '', email: '', phone: '', company: '', productType: '', quantity: '1', message: '', requiredDeliveryDate: '', materialPreference: '', processPreference: '' });
  const [showLeadForm, setShowLeadForm] = useState(false);
  const [catalogDraft, setCatalogDraft] = useState(null);
  const [catalogEditId, setCatalogEditId] = useState(null);
  const [jobEdit, setJobEdit] = useState(null);
  const [estimateDraft, setEstimateDraft] = useState(blankEstimate);
  const [showEstimateForm, setShowEstimateForm] = useState(false);
  const [saving, setSaving] = useState(false);
  const [quoteStatusFilter, setQuoteStatusFilter] = useState('');
  const canEditQuotes = ['ADMIN', 'SUPER_ADMIN', 'SALES', 'MANUFACTURING'].includes(user?.role);
  const canEditJobs = ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'INVENTORY'].includes(user?.role);
  const canEditEstimates = ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING'].includes(user?.role);
  const visibleTabs = TABS.filter((item) => item.roles.includes(user?.role));

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const role = user?.role;
      const allowed = {
        quotes: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'SALES', 'READ_ONLY'].includes(role),
        catalog: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING'].includes(role),
        estimates: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'FINANCE', 'READ_ONLY'].includes(role),
        jobs: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'INVENTORY', 'READ_ONLY'].includes(role),
        content: ['ADMIN', 'SUPER_ADMIN', 'MANUFACTURING', 'READ_ONLY'].includes(role),
        invoices: ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'].includes(role),
      };
      const empty = { data: [] };
      const [quotesResponse, catalogResponse, estimatesResponse, jobsResponse, contentResponse, invoicesResponse] = await Promise.all([
        allowed.quotes ? api.get('/api/admin/manufacturing/quotes') : Promise.resolve(empty),
        allowed.catalog ? api.get('/api/admin/manufacturing/catalog') : Promise.resolve(empty),
        allowed.estimates ? api.get('/api/admin/manufacturing/estimates') : Promise.resolve(empty),
        allowed.jobs ? api.get('/api/admin/manufacturing/jobs') : Promise.resolve(empty),
        allowed.content ? api.get('/api/admin/manufacturing-content') : Promise.resolve({ data: { content: null, published: false } }),
        allowed.invoices ? api.get('/api/admin/manufacturing/invoices') : Promise.resolve(empty),
      ]);
      setQuotes(quotesResponse.data);
      setCatalogItems(catalogResponse.data);
      setEstimates(estimatesResponse.data);
      setJobs(jobsResponse.data);
      setContent(contentResponse.data.content);
      setPublished(contentResponse.data.published);
      setInvoices(invoicesResponse.data);
    } catch (requestError) {
      setError(requestError.response?.status === 403
        ? 'Your account does not have permission to view manufacturing operations.'
        : 'Manufacturing data could not be loaded. Try again.');
    } finally {
      setLoading(false);
    }
  }, [user?.role]);

  useEffect(() => {
    if (authReady) load();
  }, [authReady, load]);

  useEffect(() => {
    if (typeof router.query.tab === 'string' && TABS.some((item) => item.id === router.query.tab)) setTab(router.query.tab);
    if (router.query.create === '1') setShowEstimateForm(true);
    if (router.query.create === 'lead') setShowLeadForm(true);
  }, [router.query]);

  useEffect(() => {
    if (visibleTabs.length && !visibleTabs.some((item) => item.id === tab)) setTab(visibleTabs[0].id);
  }, [tab, visibleTabs]);

  const qualifiedQuotes = useMemo(() => quotes.filter((quote) => quote.status === 'QUALIFIED'), [quotes]);
  const canInvoice = ['ADMIN', 'SUPER_ADMIN', 'FINANCE'].includes(user?.role);
  const canSeeInvoices = ['ADMIN', 'SUPER_ADMIN', 'FINANCE', 'READ_ONLY'].includes(user?.role);

  async function updateQuote(quote, patch) {
    setSaving(true);
    setNotice('');
    try {
      await api.put(`/api/admin/manufacturing/quotes/${quote.id}`, {
        status: patch.status ?? quote.status,
        assignedOwner: patch.assignedOwner ?? quote.assignedOwner,
        nextFollowUpDate: patch.nextFollowUpDate ?? quote.nextFollowUpDate,
        internalNotes: patch.internalNotes ?? quote.internalNotes,
      });
      setQuoteEdit(null);
      setNotice('Lead updated.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Lead could not be updated.');
    } finally {
      setSaving(false);
    }
  }

  async function createLead(event) {
    event.preventDefault();
    setSaving(true);
    try {
      await api.post('/api/admin/manufacturing/quotes', {
        ...leadDraft,
        quantity: Number(leadDraft.quantity),
        requiredDeliveryDate: leadDraft.requiredDeliveryDate || null,
      });
      setShowLeadForm(false);
      setLeadDraft({ name: '', email: '', phone: '', company: '', productType: '', quantity: '1', message: '', requiredDeliveryDate: '', materialPreference: '', processPreference: '' });
      setNotice('Manufacturing lead created.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.message || 'Lead could not be created. Check the required contact and project details.');
    } finally {
      setSaving(false);
    }
  }

  async function saveCatalogItem(event) {
    event.preventDefault();
    setSaving(true);
    setNotice('');
    try {
      const payload = {
        ...catalogDraft,
        minOrderQuantity: Number(catalogDraft.minOrderQuantity),
        materials: catalogDraft.materials.split('\n').map((item) => item.trim()).filter(Boolean),
        basePriceMin: Number(catalogDraft.basePriceMin),
        basePriceMax: Number(catalogDraft.basePriceMax),
      };
      if (catalogEditId) {
        await api.put(`/api/admin/manufacturing/catalog/${catalogEditId}`, payload);
      } else {
        await api.post('/api/admin/manufacturing/catalog', payload);
      }
      setCatalogDraft(null);
      setCatalogEditId(null);
      setNotice(catalogEditId ? 'Catalog item updated.' : 'Catalog item created.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Catalog item could not be saved. Check the required fields and price range.');
    } finally {
      setSaving(false);
    }
  }

  async function deleteCatalogItem(item) {
    if (!window.confirm(`Delete "${item.name}" from the manufacturing catalog?`)) return;
    setSaving(true);
    setNotice('');
    try {
      await api.delete(`/api/admin/manufacturing/catalog/${item.id}`);
      setNotice('Catalog item deleted.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Catalog item could not be deleted.');
    } finally {
      setSaving(false);
    }
  }

  async function saveContent(publishNow) {
    setSaving(true);
    setNotice('');
    try {
      const response = await api.put('/api/admin/manufacturing-content', { content, publish: publishNow });
      setContent(response.data.content);
      setPublished(response.data.published);
      setNotice(publishNow ? 'Manufacturing page published.' : 'Draft saved. The public page is unchanged.');
    } catch (requestError) {
      setNotice(requestError.response?.data?.message || 'Content could not be saved.');
    } finally {
      setSaving(false);
    }
  }

  async function createEstimate(event) {
    event.preventDefault();
    setSaving(true);
    setNotice('');
    try {
      const payload = {
        ...estimateDraft,
        quoteId: Number(estimateDraft.quoteId),
        expiryDate: estimateDraft.expiryDate || null,
        lineItems: estimateDraft.lineItems.map((item) => ({
          ...item,
          quantity: Number(item.quantity),
          rate: Number(item.rate),
          gstRate: Number(item.gstRate),
        })),
      };
      await api.post('/api/admin/manufacturing/estimates', payload);
      setEstimateDraft(blankEstimate());
      setShowEstimateForm(false);
      setNotice('Estimate created.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Estimate could not be saved. Check the quote status and line items.');
    } finally {
      setSaving(false);
    }
  }

  async function updateEstimateStatus(estimate, status) {
    setSaving(true);
    try {
      await api.put(`/api/admin/manufacturing/estimates/${estimate.id}/status`, { status });
      setNotice(`Estimate marked ${status.toLowerCase().replaceAll('_', ' ')}.`);
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Estimate status could not be updated.');
    } finally {
      setSaving(false);
    }
  }

  async function convertEstimate(estimate, type) {
    if (!window.confirm(`Convert ${estimate.estimateNumber} to a ${type}?`)) return;
    setSaving(true);
    try {
      const response = await api.post(`/api/admin/manufacturing/estimates/${estimate.id}/convert-to-${type}`);
      if (type === 'invoice') router.push(`/admin/invoices/${response.data.id}`);
      else setNotice(`${response.data.jobNumber} created.`);
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || `Estimate could not be converted to a ${type}.`);
    } finally {
      setSaving(false);
    }
  }

  async function saveJob(event) {
    event.preventDefault();
    setSaving(true);
    try {
      await api.put(`/api/admin/manufacturing/jobs/${jobEdit.id}`, {
        ...jobEdit,
        estimatedMaterialCost: jobEdit.estimatedMaterialCost === '' ? null : Number(jobEdit.estimatedMaterialCost),
        actualMaterialCost: jobEdit.actualMaterialCost === '' ? null : Number(jobEdit.actualMaterialCost),
      });
      setJobEdit(null);
      setNotice('Job updated.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Job could not be updated.');
    } finally {
      setSaving(false);
    }
  }

  const quoteColumns = [
    { key: 'id', label: 'Lead', render: (quote) => <div><p className="font-bold">{quote.productType}</p><p className="text-xs text-slate-500">#{quote.id} · {quote.name}</p></div> },
    { key: 'status', label: 'Status', render: (quote) => <StatusBadge value={quote.status} /> },
    { key: 'assignedOwner', label: 'Owner', render: (quote) => quote.assignedOwner || 'Unassigned' },
    { key: 'nextFollowUpDate', label: 'Next follow-up', render: (quote) => formatDate(quote.nextFollowUpDate) },
    { key: 'createdAt', label: 'Received', render: (quote) => formatDate(quote.createdAt) },
    { key: 'actions', label: 'Actions', sortable: false, render: (quote) => <button type="button" onClick={() => setQuoteEdit({ ...quote })} className="font-bold text-slate-900 underline underline-offset-2">Manage</button> },
  ];

  const estimateColumns = [
    { key: 'estimateNumber', label: 'Estimate', render: (item) => <div><p className="font-bold">{item.estimateNumber}</p><p className="text-xs text-slate-500">{item.customerName}</p></div> },
    { key: 'quoteId', label: 'Quote', render: (item) => `#${item.quoteId}` },
    { key: 'total', label: 'Total', render: (item) => formatCurrency(item.total) },
    { key: 'status', label: 'Status', render: (item) => <StatusBadge value={item.status} /> },
    { key: 'actions', label: 'Actions', sortable: false, render: (item) => <div className="flex flex-wrap gap-2">
      {canEditEstimates && item.status === 'DRAFT' && <button type="button" onClick={() => updateEstimateStatus(item, 'SENT')} className="font-semibold text-blue-700">Mark sent</button>}
      {canEditEstimates && item.status === 'SENT' && <><button type="button" onClick={() => updateEstimateStatus(item, 'ACCEPTED')} className="font-semibold text-emerald-700">Accept</button><button type="button" onClick={() => updateEstimateStatus(item, 'DECLINED')} className="font-semibold text-red-700">Decline</button></>}
      {['ACCEPTED', 'INVOICED'].includes(item.status) && canEditEstimates && <button type="button" disabled={saving} onClick={() => convertEstimate(item, 'job')} className="font-semibold text-slate-900">Create job</button>}
      {['ACCEPTED', 'CONVERTED_TO_JOB'].includes(item.status) && canInvoice && <button type="button" disabled={saving} onClick={() => convertEstimate(item, 'invoice')} className="font-semibold text-slate-900">Create invoice</button>}
    </div> },
  ];

  const jobColumns = [
    { key: 'jobNumber', label: 'Job', render: (job) => <span className="font-bold">{job.jobNumber}</span> },
    { key: 'estimateId', label: 'Estimate', render: (job) => `#${job.estimateId}` },
    { key: 'status', label: 'Status', render: (job) => <StatusBadge value={job.status} /> },
    { key: 'targetDeliveryDate', label: 'Target delivery', render: (job) => formatDate(job.targetDeliveryDate) },
    { key: 'actualMaterialCost', label: 'Material cost', render: (job) => job.actualMaterialCost == null ? '—' : formatCurrency(job.actualMaterialCost) },
    { key: 'actions', label: 'Actions', sortable: false, render: (job) => <button type="button" onClick={() => setJobEdit({ ...job, targetDeliveryDate: job.targetDeliveryDate || '', actualDeliveryDate: job.actualDeliveryDate || '', materialNotes: job.materialNotes || '', estimatedMaterialCost: job.estimatedMaterialCost ?? '', actualMaterialCost: job.actualMaterialCost ?? '' })} className="font-bold text-slate-900 underline underline-offset-2">Manage</button> },
  ];

  const catalogColumns = [
    { key: 'name', label: 'Template', render: (item) => <div><p className="font-bold">{item.name}</p><p className="max-w-sm text-xs text-slate-500">{item.description}</p></div> },
    { key: 'minOrderQuantity', label: 'MOQ', render: (item) => `${item.minOrderQuantity} units` },
    { key: 'materials', label: 'Materials', render: (item) => item.materials.join(', ') },
    { key: 'basePriceMin', label: 'Base price range', render: (item) => `${formatCurrency(item.basePriceMin)}–${formatCurrency(item.basePriceMax)}` },
    { key: 'leadTime', label: 'Lead time' },
    { key: 'published', label: 'Visibility', render: (item) => <StatusBadge value={item.published ? 'PUBLISHED' : 'DRAFT'} /> },
    { key: 'actions', label: 'Actions', sortable: false, render: (item) => <div className="flex gap-3"><button type="button" onClick={() => { setCatalogEditId(item.id); setCatalogDraft({ ...item, minOrderQuantity: String(item.minOrderQuantity), materials: item.materials.join('\n'), basePriceMin: String(item.basePriceMin), basePriceMax: String(item.basePriceMax) }); }} className="font-bold text-slate-900 underline underline-offset-2">Edit</button><button type="button" disabled={saving} onClick={() => deleteCatalogItem(item)} className="font-bold text-red-700 underline underline-offset-2 disabled:opacity-50">Delete</button></div> },
  ];

  return (
    <>
      <Head><title>Manufacturing Operations | WOODYZ</title></Head>
      <AdminLayout activeTab="manufacturing">
        <header className="mb-7 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
          <div><p className="text-xs font-bold uppercase tracking-[0.18em] text-slate-400">Operations / Manufacturing</p><h1 className="mt-2 text-3xl font-extrabold tracking-tight sm:text-4xl">Manufacturing</h1><p className="mt-2 text-sm text-slate-500">Manage leads from first inquiry through estimate and delivery.</p></div>
          <div className="flex gap-2"><span className={`rounded-full px-3 py-1.5 text-xs font-bold ${published ? 'bg-emerald-50 text-emerald-800' : 'bg-amber-50 text-amber-800'}`}>{published ? 'Public page published' : 'Public page uses fallback'}</span><button type="button" onClick={load} className="rounded-xl border border-slate-200 bg-white px-4 py-2 text-sm font-bold hover:bg-slate-50">Refresh</button></div>
        </header>
        <div role="tablist" aria-label="Manufacturing sections" className="mb-6 flex gap-1 overflow-x-auto border-b border-slate-200">
          {visibleTabs.map((item) => <button key={item.id} type="button" role="tab" aria-selected={tab === item.id} onClick={() => setTab(item.id)} className={`whitespace-nowrap border-b-2 px-4 py-3 text-sm font-bold ${tab === item.id ? 'border-slate-900 text-slate-900' : 'border-transparent text-slate-500 hover:text-slate-900'}`}>{item.label}</button>)}
        </div>
        {notice && <p role="status" className="mb-4 rounded-xl border border-slate-200 bg-white px-4 py-3 text-sm font-semibold text-slate-700">{notice}<button type="button" onClick={() => setNotice('')} aria-label="Dismiss message" className="float-right text-slate-400">×</button></p>}
        {error ? <section role="alert" className="rounded-2xl border border-red-200 bg-red-50 p-7"><h2 className="font-bold text-red-900">Manufacturing data unavailable</h2><p className="mt-2 text-sm text-red-800">{error}</p><button type="button" onClick={load} className="mt-4 rounded-lg bg-red-900 px-4 py-2 text-sm font-bold text-white">Try again</button></section>
          : tab === 'quotes' ? <div className="space-y-4"><div className="flex justify-end">{canEditQuotes && <button type="button" onClick={() => setShowLeadForm(true)} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">Add lead</button>}</div><DataTable rows={quotes} loading={loading} columns={canEditQuotes ? quoteColumns : quoteColumns.filter((column) => column.key !== 'actions')} emptyMessage="New manufacturing inquiries will appear here." filters={[{ key: 'quote-status', label: 'Status', value: quoteStatusFilter, options: QUOTE_STATUSES.map((status) => ({ value: status, label: status.replaceAll('_', ' ') })), onChange: setQuoteStatusFilter, matches: (quote, value) => quote.status === value }]} /></div>
            : tab === 'catalog' ? <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3"><div><h2 className="text-xl font-bold">Manufacturing catalog</h2><p className="mt-1 text-sm text-slate-500">Published templates appear on the public manufacturing page.</p></div><button type="button" onClick={() => { setCatalogEditId(null); setCatalogDraft(blankCatalogItem()); }} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">Add template</button></div>
              {catalogDraft && <form onSubmit={saveCatalogItem} className="grid gap-4 rounded-2xl border border-slate-200 bg-white p-5 sm:grid-cols-2">
                <div className="flex items-center justify-between sm:col-span-2"><h3 className="text-lg font-bold">{catalogEditId ? 'Edit template' : 'New template'}</h3><button type="button" onClick={() => { setCatalogDraft(null); setCatalogEditId(null); }} aria-label="Close" className="text-2xl text-slate-400">×</button></div>
                <label className="text-sm font-semibold">Name<input required maxLength={120} value={catalogDraft.name} onChange={(event) => setCatalogDraft({ ...catalogDraft, name: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Lead time<input required maxLength={120} placeholder="e.g. 2–3 weeks" value={catalogDraft.leadTime} onChange={(event) => setCatalogDraft({ ...catalogDraft, leadTime: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold sm:col-span-2">Description<textarea required maxLength={2000} rows={3} value={catalogDraft.description} onChange={(event) => setCatalogDraft({ ...catalogDraft, description: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Minimum order quantity<input required type="number" min="1" max="1000000" step="1" value={catalogDraft.minOrderQuantity} onChange={(event) => setCatalogDraft({ ...catalogDraft, minOrderQuantity: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Material options<textarea required rows={3} placeholder={'MDF\nAcrylic'} value={catalogDraft.materials} onChange={(event) => setCatalogDraft({ ...catalogDraft, materials: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /><span className="text-xs font-normal text-slate-500">One option per line.</span></label>
                <label className="text-sm font-semibold">Base price minimum (INR)<input required type="number" min="0.01" step="0.01" value={catalogDraft.basePriceMin} onChange={(event) => setCatalogDraft({ ...catalogDraft, basePriceMin: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Base price maximum (INR)<input required type="number" min="0.01" step="0.01" value={catalogDraft.basePriceMax} onChange={(event) => setCatalogDraft({ ...catalogDraft, basePriceMax: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="flex items-center gap-2 text-sm font-semibold sm:col-span-2"><input type="checkbox" checked={catalogDraft.published} onChange={(event) => setCatalogDraft({ ...catalogDraft, published: event.target.checked })} /> Publish on /manufacturing</label>
                <button disabled={saving} type="submit" className="rounded-xl bg-slate-900 px-4 py-3 text-sm font-bold text-white disabled:opacity-50 sm:col-span-2">{saving ? 'Saving…' : catalogEditId ? 'Save changes' : 'Create template'}</button>
              </form>}
              <DataTable rows={catalogItems} loading={loading} columns={catalogColumns} emptyMessage="No manufacturing templates yet." />
            </div>
            : tab === 'estimates' ? <div className="space-y-7">
              <div className="flex flex-wrap items-center justify-between gap-3"><h2 className="text-xl font-bold">Estimates</h2>{canEditEstimates && <button type="button" disabled={!qualifiedQuotes.length} onClick={() => setShowEstimateForm(!showEstimateForm)} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white disabled:opacity-40">{showEstimateForm ? 'Close form' : 'Create estimate'}</button>}</div>
              {showEstimateForm && canEditEstimates && <form onSubmit={createEstimate} className="grid gap-4 rounded-2xl border border-slate-200 bg-white p-5 sm:grid-cols-2">
                <h3 className="text-lg font-bold sm:col-span-2">New estimate from a qualified quote</h3>
                <label className="text-sm font-semibold">Qualified quote<select required value={estimateDraft.quoteId} onChange={(event) => { const quote = qualifiedQuotes.find((item) => item.id === Number(event.target.value)); setEstimateDraft({ ...estimateDraft, quoteId: event.target.value, customerName: quote?.name || '' }); }} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"><option value="">Select a quote</option>{qualifiedQuotes.map((quote) => <option key={quote.id} value={quote.id}>#{quote.id} · {quote.name} · {quote.productType}</option>)}</select></label>
                <label className="text-sm font-semibold">Customer name<input required maxLength={160} value={estimateDraft.customerName} onChange={(event) => setEstimateDraft({ ...estimateDraft, customerName: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Customer GSTIN<input maxLength={15} value={estimateDraft.customerGstin} onChange={(event) => setEstimateDraft({ ...estimateDraft, customerGstin: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <label className="text-sm font-semibold">Tax mode<select value={estimateDraft.taxMode} onChange={(event) => setEstimateDraft({ ...estimateDraft, taxMode: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"><option value="CGST_SGST">CGST + SGST</option><option value="IGST">IGST</option></select></label>
                <label className="text-sm font-semibold">Expiry date<input type="date" value={estimateDraft.expiryDate} onChange={(event) => setEstimateDraft({ ...estimateDraft, expiryDate: event.target.value || null })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                <div className="space-y-3 sm:col-span-2"><p className="text-sm font-bold">Line items</p>{estimateDraft.lineItems.map((line, index) => <div key={index} className="grid gap-2 sm:grid-cols-5">
                  {['description', 'hsnSac', 'quantity', 'rate', 'gstRate'].map((key) => <label key={key} className="text-xs font-semibold capitalize text-slate-500">{key}<input required={key !== 'hsnSac'} type={['quantity', 'rate', 'gstRate'].includes(key) ? 'number' : 'text'} min={['quantity', 'rate', 'gstRate'].includes(key) ? '0' : undefined} step={key === 'quantity' ? '0.001' : key === 'description' || key === 'hsnSac' ? undefined : '0.01'} value={line[key]} onChange={(event) => setEstimateDraft((current) => ({ ...current, lineItems: current.lineItems.map((item, lineIndex) => lineIndex === index ? { ...item, [key]: event.target.value } : item) }))} className="mt-1 w-full rounded-lg border border-slate-300 px-2 py-2" /></label>)}
                </div>)}<button type="button" onClick={() => setEstimateDraft({ ...estimateDraft, lineItems: [...estimateDraft.lineItems, { description: '', hsnSac: '', quantity: '1', rate: '0', gstRate: '18' }] })} className="text-sm font-bold text-blue-700">+ Add line item</button></div>
                <button disabled={saving} type="submit" className="rounded-xl bg-slate-900 px-4 py-3 text-sm font-bold text-white disabled:opacity-50 sm:col-span-2">{saving ? 'Saving…' : 'Save draft estimate'}</button>
              </form>}
              <DataTable rows={estimates} loading={loading} columns={canEditEstimates || canInvoice ? estimateColumns : estimateColumns.filter((column) => column.key !== 'actions')} emptyMessage="No estimates yet. Qualify an inquiry to create one." />
              {canSeeInvoices && <div><h2 className="mb-3 text-xl font-bold">Invoices</h2><DataTable rows={invoices} loading={loading} columns={[
                { key: 'invoiceNumber', label: 'Invoice', render: (item) => <span className="font-bold">{item.invoiceNumber}</span> },
                { key: 'customerName', label: 'Customer' },
                { key: 'total', label: 'Total', render: (item) => formatCurrency(item.total) },
                { key: 'status', label: 'Status', render: (item) => <StatusBadge value={item.status} /> },
                { key: 'view', label: 'Document', sortable: false, render: (item) => <a href={`/admin/invoices/${item.id}`} className="font-bold text-blue-700">Print view</a> },
              ]} emptyMessage="No invoices have been issued." /></div>}
            </div>
            : tab === 'jobs' ? <DataTable rows={jobs} loading={loading} columns={canEditJobs ? jobColumns : jobColumns.filter((column) => column.key !== 'actions')} emptyMessage="Accepted estimates can be converted into manufacturing jobs." />
              : <div className="grid gap-6 xl:grid-cols-[1.2fr_.8fr]">
                {!content ? <p className="text-sm text-slate-500">Page content unavailable.</p> : <form onSubmit={(event) => { event.preventDefault(); saveContent(false); }} className="space-y-4 rounded-2xl border border-slate-200 bg-white p-5">
                  <div><h2 className="text-xl font-bold">Public page content</h2><p className="mt-1 text-sm text-slate-500">Save a draft for review, then publish when approved.</p></div>
                  <label className="block text-sm font-semibold">Headline<input maxLength={200} required value={content.headline || ''} onChange={(event) => setContent({ ...content, headline: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                  <label className="block text-sm font-semibold">Intro<textarea maxLength={3000} required rows={3} value={content.intro || ''} onChange={(event) => setContent({ ...content, intro: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                  {['capabilities', 'categories', 'gallery'].map((key) => <label key={key} className="block text-sm font-semibold capitalize">{key}<textarea rows={3} value={(content[key] || []).join('\n')} onChange={(event) => setContent({ ...content, [key]: event.target.value.split('\n').map((item) => item.trim()).filter(Boolean) })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /><span className="text-xs font-normal text-slate-500">{key === 'gallery' ? 'One approved image URL per line.' : 'One entry per line.'}</span></label>)}
                  <label className="block text-sm font-semibold">FAQs<textarea rows={5} value={(content.faqs || []).map((faq) => `${faq.question} | ${faq.answer}`).join('\n')} onChange={(event) => setContent({ ...content, faqs: event.target.value.split('\n').filter(Boolean).map((line) => { const [question = '', ...answer] = line.split('|'); return { question: question.trim(), answer: answer.join('|').trim() }; }) })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /><span className="text-xs font-normal text-slate-500">One question and answer per line, separated by |.</span></label>
                  <label className="block text-sm font-semibold">Contact CTA<input maxLength={200} value={content.contactCta || ''} onChange={(event) => setContent({ ...content, contactCta: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                  <div className="flex flex-wrap gap-2"><button type="submit" disabled={saving} className="rounded-xl border border-slate-300 px-4 py-2.5 text-sm font-bold hover:bg-slate-50">Save draft</button><button type="button" disabled={saving} onClick={() => saveContent(true)} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white disabled:opacity-50">Publish</button></div>
                </form>}
                <section className="rounded-2xl border border-slate-200 bg-white p-5"><p className="text-xs font-bold uppercase tracking-wider text-slate-400">Preview</p><h2 className="mt-4 text-3xl font-extrabold">{content?.headline}</h2><p className="mt-3 leading-relaxed text-slate-600">{content?.intro}</p><h3 className="mt-6 font-bold">Capabilities</h3><ul className="mt-2 list-inside list-disc text-sm text-slate-600">{(content?.capabilities || []).map((item) => <li key={item}>{item}</li>)}</ul><h3 className="mt-5 font-bold">FAQs</h3>{(content?.faqs || []).map((faq, index) => <div key={index} className="mt-3"><p className="font-semibold">{faq.question}</p><p className="text-sm text-slate-600">{faq.answer}</p></div>)}<a href="#quote" className="mt-6 inline-block rounded-lg bg-slate-900 px-4 py-3 text-sm font-bold text-white no-underline">{content?.contactCta || 'Get a quote'}</a></section>
              </div>}
        {quoteEdit && <div className="fixed inset-0 z-[70] flex items-center justify-center bg-slate-950/40 p-4"><form onSubmit={(event) => { event.preventDefault(); updateQuote(quoteEdit, quoteEdit); }} className="w-full max-w-xl space-y-4 rounded-2xl bg-white p-6 shadow-2xl"><div className="flex items-center justify-between"><h2 className="text-xl font-bold">Manage quote #{quoteEdit.id}</h2><button type="button" onClick={() => setQuoteEdit(null)} aria-label="Close" className="text-2xl text-slate-400">×</button></div><label className="block text-sm font-semibold">Status<select value={quoteEdit.status} onChange={(event) => setQuoteEdit({ ...quoteEdit, status: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2">{QUOTE_STATUSES.map((status) => <option key={status}>{status}</option>)}</select></label><label className="block text-sm font-semibold">Assigned owner (staff username)<input maxLength={80} value={quoteEdit.assignedOwner || ''} onChange={(event) => setQuoteEdit({ ...quoteEdit, assignedOwner: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label><label className="block text-sm font-semibold">Next follow-up<input type="date" value={quoteEdit.nextFollowUpDate || ''} onChange={(event) => setQuoteEdit({ ...quoteEdit, nextFollowUpDate: event.target.value || null })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label><label className="block text-sm font-semibold">Internal notes<textarea maxLength={5000} rows={4} value={quoteEdit.internalNotes || ''} onChange={(event) => setQuoteEdit({ ...quoteEdit, internalNotes: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label><button disabled={saving} className="rounded-xl bg-slate-900 px-5 py-3 text-sm font-bold text-white disabled:opacity-50">Save changes</button></form></div>}
        {showLeadForm && <div className="fixed inset-0 z-[70] flex items-center justify-center overflow-y-auto bg-slate-950/40 p-4"><form onSubmit={createLead} className="my-auto grid w-full max-w-2xl gap-4 rounded-2xl bg-white p-6 shadow-2xl sm:grid-cols-2"><div className="flex items-center justify-between sm:col-span-2"><h2 className="text-xl font-bold">Add manufacturing lead</h2><button type="button" onClick={() => setShowLeadForm(false)} aria-label="Close" className="text-2xl text-slate-400">×</button></div>{[['name', 'Contact name'], ['email', 'Email'], ['phone', 'Phone'], ['company', 'Company'], ['productType', 'Product or project'], ['quantity', 'Quantity'], ['requiredDeliveryDate', 'Required delivery date'], ['materialPreference', 'Material preference'], ['processPreference', 'Process preference']].map(([key, label]) => <label key={key} className="text-sm font-semibold">{label}<input required={['name', 'email', 'phone', 'productType', 'quantity'].includes(key)} type={key === 'email' ? 'email' : key === 'requiredDeliveryDate' ? 'date' : key === 'quantity' ? 'number' : 'text'} min={key === 'quantity' ? '1' : undefined} value={leadDraft[key]} onChange={(event) => setLeadDraft({ ...leadDraft, [key]: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>)}<label className="text-sm font-semibold sm:col-span-2">Project details<textarea required minLength={10} maxLength={5000} rows={4} value={leadDraft.message} onChange={(event) => setLeadDraft({ ...leadDraft, message: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label><button disabled={saving} className="rounded-xl bg-slate-900 px-5 py-3 text-sm font-bold text-white disabled:opacity-50 sm:col-span-2">Create lead</button></form></div>}
        {jobEdit && <div className="fixed inset-0 z-[70] flex items-center justify-center bg-slate-950/40 p-4"><form onSubmit={saveJob} className="w-full max-w-xl space-y-4 rounded-2xl bg-white p-6 shadow-2xl"><div className="flex items-center justify-between"><h2 className="text-xl font-bold">Update {jobEdit.jobNumber}</h2><button type="button" onClick={() => setJobEdit(null)} aria-label="Close" className="text-2xl text-slate-400">×</button></div><label className="block text-sm font-semibold">Status<select value={jobEdit.status} onChange={(event) => setJobEdit({ ...jobEdit, status: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2">{JOB_STATUSES.map((status) => <option key={status}>{status}</option>)}</select></label><div className="grid gap-3 sm:grid-cols-2">{[['targetDeliveryDate', 'Target delivery'], ['actualDeliveryDate', 'Actual delivery'], ['estimatedMaterialCost', 'Estimated material cost'], ['actualMaterialCost', 'Actual material cost']].map(([key, label]) => <label key={key} className="text-sm font-semibold">{label}<input type={key.includes('Date') ? 'date' : 'number'} min={key.includes('Cost') ? '0' : undefined} step={key.includes('Cost') ? '0.01' : undefined} value={jobEdit[key]} onChange={(event) => setJobEdit({ ...jobEdit, [key]: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>)}</div><label className="block text-sm font-semibold">Material notes<textarea maxLength={5000} rows={3} value={jobEdit.materialNotes} onChange={(event) => setJobEdit({ ...jobEdit, materialNotes: event.target.value })} className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label><button disabled={saving} className="rounded-xl bg-slate-900 px-5 py-3 text-sm font-bold text-white disabled:opacity-50">Save job</button></form></div>}
      </AdminLayout>
    </>
  );
}
