import { useCallback, useEffect, useMemo, useState } from 'react';
import Head from 'next/head';
import AdminLayout from '../../components/admin/AdminLayout';
import DataTable from '../../components/admin/DataTable';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import api from '../../lib/api';
import { formatCurrency } from '../../lib/currency';

const TABS = ['Stock Overview', 'Stock Ledger', 'Purchase Orders', 'Suppliers'];
const blankItem = () => ({ sku: '', name: '', itemType: 'RAW_MATERIAL', category: '', unit: 'sheet', openingStock: '0', reorderLevel: '0', unitCost: '0', productId: '' });
const blankSupplier = () => ({ partyType: 'SUPPLIER', name: '', businessName: '', phone: '', email: '', gstin: '', billingAddress: '', shippingAddress: '', stateCode: '', openingBalance: '0', notes: '' });
const blankPoLine = () => ({ inventoryItemId: '', quantity: '1', unitCost: '0', taxRatePercent: '18' });
const MOVEMENT_TYPES = ['OPENING', 'PURCHASE_RECEIPT', 'SALE_DEDUCTION', 'PRODUCTION_USAGE', 'RETURN', 'ADJUSTMENT'];

function Field({ label, children }) {
  return <label className="block text-sm font-semibold text-slate-700">{label}{children}</label>;
}

function Modal({ title, onClose, children }) {
  return <div className="fixed inset-0 z-[70] flex items-center justify-center bg-slate-950/40 p-4" role="presentation">
    <section role="dialog" aria-modal="true" aria-label={title} className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-2xl bg-white p-6 shadow-2xl">
      <div className="mb-5 flex items-center justify-between"><h2 className="text-xl font-extrabold">{title}</h2><button type="button" onClick={onClose} className="rounded-lg px-3 py-1 text-slate-500 hover:bg-slate-100" aria-label="Close dialog">✕</button></div>
      {children}
    </section>
  </div>;
}

export default function AdminInventory() {
  const { isReady, user } = useAuthGuard({ requiredRole: ['ADMIN', 'SUPER_ADMIN', 'INVENTORY', 'READ_ONLY'], redirectTo: '/' });
  const [tab, setTab] = useState(TABS[0]);
  const [items, setItems] = useState([]);
  const [movements, setMovements] = useState([]);
  const [orders, setOrders] = useState([]);
  const [suppliers, setSuppliers] = useState([]);
  const [lowStock, setLowStock] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [modal, setModal] = useState('');
  const [itemDraft, setItemDraft] = useState(blankItem);
  const [adjustDraft, setAdjustDraft] = useState({ inventoryItemId: '', quantityDelta: '', reason: '' });
  const [supplierDraft, setSupplierDraft] = useState(blankSupplier);
  const [supplierId, setSupplierId] = useState(null);
  const [poDraft, setPoDraft] = useState({ supplierId: '', expectedDate: '', lines: [blankPoLine()] });
  const [receivingOrder, setReceivingOrder] = useState(null);
  const [receiptLines, setReceiptLines] = useState({});
  const [movementItemFilter, setMovementItemFilter] = useState('');
  const [movementTypeFilter, setMovementTypeFilter] = useState('');
  const [itemTypeFilter, setItemTypeFilter] = useState('');
  const [poSupplierFilter, setPoSupplierFilter] = useState('');
  const canEdit = ['ADMIN', 'SUPER_ADMIN', 'INVENTORY'].includes(user?.role);

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const [itemResponse, movementResponse, poResponse, supplierResponse, summaryResponse] = await Promise.all([
        api.get('/api/admin/inventory/items'),
        api.get('/api/admin/inventory/movements'),
        api.get('/api/admin/purchase-orders'),
        api.get('/api/admin/parties', { params: { type: 'SUPPLIER' } }),
        api.get('/api/admin/inventory/summary'),
      ]);
      setItems(itemResponse.data);
      setMovements(movementResponse.data);
      setOrders(poResponse.data);
      setSuppliers(supplierResponse.data);
      setLowStock(summaryResponse.data.lowStockItems);
    } catch (requestError) {
      setError(requestError.response?.data?.error || 'Inventory records could not be loaded. Try again.');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { if (isReady) load(); }, [isReady, load]);

  const filteredMovements = useMemo(() => movements.filter((movement) =>
    (!movementItemFilter || String(movement.inventoryItemId) === movementItemFilter)
    && (!movementTypeFilter || movement.movementType === movementTypeFilter)), [movements, movementItemFilter, movementTypeFilter]);
  const filteredItems = useMemo(() => items.filter((item) => !itemTypeFilter || item.itemType === itemTypeFilter), [items, itemTypeFilter]);
  const filteredOrders = useMemo(() => orders.filter((order) => !poSupplierFilter || String(order.supplierId) === poSupplierFilter), [orders, poSupplierFilter]);

  async function submitItem(event) {
    event.preventDefault();
    try {
      await api.post('/api/admin/inventory/items', {
        ...itemDraft,
        openingStock: Number(itemDraft.openingStock),
        reorderLevel: Number(itemDraft.reorderLevel),
        unitCost: Number(itemDraft.unitCost),
        productId: itemDraft.productId ? Number(itemDraft.productId) : null,
      });
      setModal('');
      setItemDraft(blankItem());
      setNotice('Inventory item created.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Item could not be saved.');
    }
  }

  async function submitAdjustment(event) {
    event.preventDefault();
    try {
      await api.post('/api/admin/inventory/adjust', { ...adjustDraft, inventoryItemId: Number(adjustDraft.inventoryItemId), quantityDelta: Number(adjustDraft.quantityDelta) });
      setModal('');
      setAdjustDraft({ inventoryItemId: '', quantityDelta: '', reason: '' });
      setNotice('Stock adjustment recorded in the ledger.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Stock adjustment was rejected.');
    }
  }

  async function saveSupplier(event) {
    event.preventDefault();
    try {
      const payload = { ...supplierDraft, openingBalance: Number(supplierDraft.openingBalance), stateCode: supplierDraft.stateCode || null };
      if (supplierId) await api.put(`/api/admin/parties/${supplierId}`, payload);
      else await api.post('/api/admin/parties', payload);
      setModal('');
      setSupplierId(null);
      setSupplierDraft(blankSupplier());
      setNotice('Supplier saved.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Supplier could not be saved.');
    }
  }

  async function deleteSupplier(supplier) {
    if (!window.confirm(`Delete ${supplier.name}? Linked records cannot be deleted.`)) return;
    try {
      await api.delete(`/api/admin/parties/${supplier.id}`);
      setNotice('Supplier deleted.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Supplier could not be deleted.');
    }
  }

  async function savePurchaseOrder(event) {
    event.preventDefault();
    try {
      await api.post('/api/admin/purchase-orders', {
        ...poDraft,
        supplierId: Number(poDraft.supplierId),
        expectedDate: poDraft.expectedDate || null,
        lines: poDraft.lines.map((line) => ({ ...line, inventoryItemId: Number(line.inventoryItemId), quantity: Number(line.quantity), unitCost: Number(line.unitCost), taxRatePercent: Number(line.taxRatePercent) })),
      });
      setModal('');
      setPoDraft({ supplierId: '', expectedDate: '', lines: [blankPoLine()] });
      setNotice('Purchase order saved as draft.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Purchase order could not be saved.');
    }
  }

  async function changePoStatus(order, status) {
    try {
      await api.put(`/api/admin/purchase-orders/${order.id}/status`, { status });
      setNotice(`Purchase order marked ${status.toLowerCase().replaceAll('_', ' ')}.`);
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Purchase order status could not be changed.');
    }
  }

  function openReceipt(order) {
    setReceivingOrder(order);
    setReceiptLines(Object.fromEntries(order.lines.filter((line) => Number(line.quantity) > Number(line.receivedQuantity))
      .map((line) => [line.id, ''])));
    setModal('receipt');
  }

  async function submitReceipt(event) {
    event.preventDefault();
    const lines = Object.entries(receiptLines).filter(([, quantity]) => Number(quantity) > 0)
      .map(([lineId, quantity]) => ({ lineId: Number(lineId), quantity: Number(quantity) }));
    try {
      await api.post(`/api/admin/purchase-orders/${receivingOrder.id}/receive`, { lines });
      setModal('');
      setReceivingOrder(null);
      setNotice('Goods received; inventory and stock ledger updated.');
      await load();
    } catch (requestError) {
      setNotice(requestError.response?.data?.error || 'Goods receipt could not be recorded.');
    }
  }

  const itemColumns = [
    { key: 'name', label: 'Item', render: (item) => <><p className="font-bold">{item.name}</p><p className="text-xs text-slate-400">{item.sku} · {item.category}</p></> },
    { key: 'itemType', label: 'Type', render: (item) => item.itemType.replaceAll('_', ' ') },
    { key: 'currentStock', label: 'Available', render: (item) => <span className={Number(item.currentStock) <= Number(item.reorderLevel) ? 'font-bold text-amber-700' : ''}>{item.currentStock} {item.unit}</span> },
    { key: 'unitCost', label: 'Unit cost', render: (item) => formatCurrency(item.unitCost) },
    { key: 'reorderLevel', label: 'Reorder at', render: (item) => `${item.reorderLevel} ${item.unit}` },
  ];
  const movementColumns = [
    { key: 'createdAt', label: 'Date' },
    { key: 'inventoryItemId', label: 'Item', render: (row) => items.find((item) => item.id === row.inventoryItemId)?.name || `Item ${row.inventoryItemId}` },
    { key: 'movementType', label: 'Movement', render: (row) => row.movementType.replaceAll('_', ' ') },
    { key: 'quantityDelta', label: 'Change', render: (row) => `${row.quantityDelta}` },
    { key: 'reason', label: 'Reason' },
    { key: 'actorUsername', label: 'Recorded by' },
  ];
  const poColumns = [
    { key: 'poNumber', label: 'Purchase order', render: (order) => <><p className="font-bold">{order.poNumber}</p><p className="text-xs text-slate-400">{order.supplierName}</p></> },
    { key: 'status', label: 'Status' },
    { key: 'expectedDate', label: 'Expected' },
    { key: 'grandTotal', label: 'Total', render: (order) => formatCurrency(order.grandTotal) },
    { key: 'lines', label: 'Items', sortable: false, render: (order) => <div className="flex flex-wrap gap-2">{canEdit && order.status === 'DRAFT' && <button type="button" onClick={() => changePoStatus(order, 'SENT')} className="font-bold text-blue-700">Mark sent</button>}{canEdit && ['SENT', 'PARTIALLY_RECEIVED'].includes(order.status) && <><button type="button" onClick={() => openReceipt(order)} className="font-bold text-emerald-700">Receive goods</button><button type="button" onClick={() => changePoStatus(order, 'CANCELLED')} className="font-bold text-red-700">Cancel</button></>}</div> },
  ];
  const supplierColumns = [
    { key: 'name', label: 'Supplier', render: (supplier) => <><p className="font-bold">{supplier.businessName || supplier.name}</p><p className="text-xs text-slate-400">{supplier.phone || supplier.email}</p></> },
    { key: 'gstin', label: 'GSTIN' },
    { key: 'payableBalance', label: 'Payable balance', render: (supplier) => formatCurrency(supplier.payableBalance ?? supplier.openingBalance) },
    { key: 'id', label: 'Linked POs', render: (supplier) => <button type="button" onClick={() => { setPoSupplierFilter(String(supplier.id)); setTab('Purchase Orders'); }} className="font-semibold text-blue-700">{orders.filter((order) => order.supplierId === supplier.id).length} purchase orders</button> },
    { key: 'actions', label: 'Actions', sortable: false, render: (supplier) => canEdit && <div className="flex gap-3"><button type="button" onClick={() => { setSupplierId(supplier.id); setSupplierDraft({ ...supplier, openingBalance: String(supplier.openingBalance) }); setModal('supplier'); }} className="font-bold text-slate-700">Edit</button><button type="button" onClick={() => deleteSupplier(supplier)} className="font-bold text-red-700">Delete</button></div> },
  ];

  return <>
    <Head><title>Inventory & Purchases | WOODYZ</title></Head>
    <AdminLayout activeTab="inventory">
      <header className="mb-7 flex flex-wrap items-end justify-between gap-4">
        <div><p className="text-xs font-bold uppercase tracking-[0.18em] text-slate-400">Inventory & procurement</p><h1 className="mt-2 text-3xl font-extrabold">Stock, suppliers and purchases</h1><p className="mt-2 text-sm text-slate-500">Every stock change is recorded in an append-only ledger.</p></div>
        <div className="flex gap-2">{canEdit && tab === 'Stock Overview' && <><button type="button" onClick={() => setModal('adjust')} className="rounded-xl border border-slate-300 bg-white px-4 py-2.5 text-sm font-bold">Adjust stock</button><button type="button" onClick={() => { setItemDraft(blankItem()); setModal('item'); }} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Add item</button></>}{canEdit && tab === 'Purchase Orders' && <button type="button" onClick={() => setModal('po')} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Create PO</button>}{canEdit && tab === 'Suppliers' && <button type="button" onClick={() => { setSupplierId(null); setSupplierDraft(blankSupplier()); setModal('supplier'); }} className="rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-bold text-white">+ Add supplier</button>}<button type="button" onClick={load} disabled={loading} className="rounded-xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-bold">Refresh</button></div>
      </header>
      {error && <div role="alert" className="mb-4 rounded-xl border border-red-200 bg-red-50 p-4 text-sm text-red-800">{error}<button type="button" onClick={load} className="ml-3 font-bold underline">Retry</button></div>}
      {notice && <p role="status" className="mb-4 rounded-xl bg-emerald-50 p-3 text-sm font-semibold text-emerald-800">{notice}</p>}
      <div className="mb-5 flex flex-wrap gap-2 border-b border-slate-200">{TABS.map((name) => <button key={name} type="button" onClick={() => setTab(name)} className={`border-b-2 px-4 py-3 text-sm font-bold ${tab === name ? 'border-slate-900 text-slate-900' : 'border-transparent text-slate-500'}`}>{name}{name === 'Stock Overview' && lowStock > 0 && <span className="ml-2 rounded-full bg-amber-100 px-2 py-0.5 text-xs text-amber-800">{lowStock} low</span>}</button>)}</div>
      {tab === 'Stock Overview' && <DataTable rows={filteredItems} loading={loading} columns={itemColumns} emptyMessage="Add finished goods or raw materials to start tracking stock." filters={[{ key: 'itemType', label: 'Stock type', value: itemTypeFilter, options: [{ value: 'FINISHED_GOOD', label: 'Finished goods' }, { value: 'RAW_MATERIAL', label: 'Raw materials' }], onChange: setItemTypeFilter, matches: (item, value) => item.itemType === value }]} />}
      {tab === 'Stock Ledger' && <><div className="mb-3 flex flex-wrap gap-3"><label className="text-xs font-semibold text-slate-500">Item<select value={movementItemFilter} onChange={(event) => setMovementItemFilter(event.target.value)} className="ml-2 rounded-lg border border-slate-200 bg-white p-2 text-sm"><option value="">All items</option>{items.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}</select></label><label className="text-xs font-semibold text-slate-500">Movement<select value={movementTypeFilter} onChange={(event) => setMovementTypeFilter(event.target.value)} className="ml-2 rounded-lg border border-slate-200 bg-white p-2 text-sm"><option value="">All movements</option>{MOVEMENT_TYPES.map((type) => <option key={type}>{type}</option>)}</select></label></div><DataTable rows={filteredMovements} loading={loading} columns={movementColumns} emptyMessage="No stock movements have been recorded." /></>}
      {tab === 'Purchase Orders' && <><div className="mb-3 flex items-center gap-2 text-sm"><label htmlFor="po-supplier-filter" className="font-semibold text-slate-500">Supplier</label><select id="po-supplier-filter" value={poSupplierFilter} onChange={(event) => setPoSupplierFilter(event.target.value)} className="rounded-lg border border-slate-200 bg-white p-2"><option value="">All suppliers</option>{suppliers.map((supplier) => <option key={supplier.id} value={supplier.id}>{supplier.businessName || supplier.name}</option>)}</select>{poSupplierFilter && <button type="button" onClick={() => setPoSupplierFilter('')} className="font-semibold text-blue-700">Clear filter</button>}</div><DataTable rows={filteredOrders} loading={loading} columns={poColumns} emptyMessage="Create a purchase order to record planned supplier deliveries." /></>}
      {tab === 'Suppliers' && <DataTable rows={suppliers} loading={loading} columns={supplierColumns} emptyMessage="Add suppliers to create purchase orders." />}
    </AdminLayout>
    {modal === 'item' && <Modal title="Add inventory item" onClose={() => setModal('')}><form onSubmit={submitItem} className="grid gap-4 sm:grid-cols-2">
      <Field label="SKU"><input required maxLength={80} value={itemDraft.sku} onChange={(e) => setItemDraft({ ...itemDraft, sku: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Item name"><input required value={itemDraft.name} onChange={(e) => setItemDraft({ ...itemDraft, name: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Type"><select value={itemDraft.itemType} onChange={(e) => setItemDraft({ ...itemDraft, itemType: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option value="RAW_MATERIAL">Raw material</option><option value="FINISHED_GOOD">Finished good</option></select></Field>
      <Field label="Category"><input required value={itemDraft.category} onChange={(e) => setItemDraft({ ...itemDraft, category: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Unit"><select value={itemDraft.unit} onChange={(e) => setItemDraft({ ...itemDraft, unit: e.target.value })} className="mt-1 w-full rounded-lg border p-2">{['pcs', 'sqft', 'kg', 'sheet'].map((unit) => <option key={unit}>{unit}</option>)}</select></Field>
      <Field label="Linked product ID (optional)"><input type="number" min="1" value={itemDraft.productId} onChange={(e) => setItemDraft({ ...itemDraft, productId: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Opening stock"><input required type="number" min="0" step="0.001" value={itemDraft.openingStock} onChange={(e) => setItemDraft({ ...itemDraft, openingStock: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Reorder level"><input required type="number" min="0" step="0.001" value={itemDraft.reorderLevel} onChange={(e) => setItemDraft({ ...itemDraft, reorderLevel: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Unit cost (₹)"><input required type="number" min="0" step="0.01" value={itemDraft.unitCost} onChange={(e) => setItemDraft({ ...itemDraft, unitCost: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <div className="flex justify-end gap-2 sm:col-span-2"><button type="button" onClick={() => setModal('')} className="rounded-lg border px-4 py-2 font-semibold">Cancel</button><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save item</button></div>
    </form></Modal>}
    {modal === 'adjust' && <Modal title="Adjust stock" onClose={() => setModal('')}><form onSubmit={submitAdjustment} className="space-y-4">
      <Field label="Item"><select required value={adjustDraft.inventoryItemId} onChange={(e) => setAdjustDraft({ ...adjustDraft, inventoryItemId: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option value="">Select item</option>{items.map((item) => <option key={item.id} value={item.id}>{item.name} ({item.currentStock} {item.unit})</option>)}</select></Field>
      <Field label="Quantity change (negative to reduce)"><input required type="number" step="0.001" value={adjustDraft.quantityDelta} onChange={(e) => setAdjustDraft({ ...adjustDraft, quantityDelta: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Reason (required)"><textarea required maxLength={500} value={adjustDraft.reason} onChange={(e) => setAdjustDraft({ ...adjustDraft, reason: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <div className="flex justify-end"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Record adjustment</button></div>
    </form></Modal>}
    {modal === 'supplier' && <Modal title={supplierId ? 'Edit supplier' : 'Add supplier'} onClose={() => setModal('')}><form onSubmit={saveSupplier} className="grid gap-4 sm:grid-cols-2">
      <Field label="Contact name"><input required value={supplierDraft.name} onChange={(e) => setSupplierDraft({ ...supplierDraft, name: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Business name"><input value={supplierDraft.businessName || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, businessName: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Phone"><input value={supplierDraft.phone || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, phone: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Email"><input type="email" value={supplierDraft.email || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, email: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="GSTIN"><input maxLength={15} value={supplierDraft.gstin || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, gstin: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="GST state code"><input maxLength={2} pattern="[0-9]{2}" value={supplierDraft.stateCode || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, stateCode: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Billing address"><textarea value={supplierDraft.billingAddress || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, billingAddress: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Shipping address"><textarea value={supplierDraft.shippingAddress || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, shippingAddress: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <Field label="Opening payable (₹; negative for credit)"><input type="number" step="0.01" value={supplierDraft.openingBalance} onChange={(e) => setSupplierDraft({ ...supplierDraft, openingBalance: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Notes"><input value={supplierDraft.notes || ''} onChange={(e) => setSupplierDraft({ ...supplierDraft, notes: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>
      <div className="flex justify-end gap-2 sm:col-span-2"><button type="button" onClick={() => setModal('')} className="rounded-lg border px-4 py-2">Cancel</button><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save supplier</button></div>
    </form></Modal>}
    {modal === 'po' && <Modal title="Create purchase order" onClose={() => setModal('')}><form onSubmit={savePurchaseOrder} className="space-y-4">
      <div className="grid gap-4 sm:grid-cols-2"><Field label="Supplier"><select required value={poDraft.supplierId} onChange={(e) => setPoDraft({ ...poDraft, supplierId: e.target.value })} className="mt-1 w-full rounded-lg border p-2"><option value="">Select supplier</option>{suppliers.map((supplier) => <option key={supplier.id} value={supplier.id}>{supplier.businessName || supplier.name}</option>)}</select></Field><Field label="Expected date"><input type="date" value={poDraft.expectedDate} onChange={(e) => setPoDraft({ ...poDraft, expectedDate: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field></div>
      {poDraft.lines.map((line, index) => <div key={index} className="grid gap-3 rounded-xl border border-slate-200 p-3 sm:grid-cols-4"><Field label="Stock item"><select required value={line.inventoryItemId} onChange={(e) => setPoDraft({ ...poDraft, lines: poDraft.lines.map((item, i) => i === index ? { ...item, inventoryItemId: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2"><option value="">Select item</option>{items.map((item) => <option key={item.id} value={item.id}>{item.name} ({item.unit})</option>)}</select></Field><Field label="Qty"><input type="number" min="0.001" step="0.001" required value={line.quantity} onChange={(e) => setPoDraft({ ...poDraft, lines: poDraft.lines.map((item, i) => i === index ? { ...item, quantity: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="Unit cost"><input type="number" min="0" step="0.01" required value={line.unitCost} onChange={(e) => setPoDraft({ ...poDraft, lines: poDraft.lines.map((item, i) => i === index ? { ...item, unitCost: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2" /></Field><Field label="GST rate"><select value={line.taxRatePercent} onChange={(e) => setPoDraft({ ...poDraft, lines: poDraft.lines.map((item, i) => i === index ? { ...item, taxRatePercent: e.target.value } : item) })} className="mt-1 w-full rounded-lg border p-2">{[0, 5, 12, 18, 28].map((rate) => <option key={rate}>{rate}</option>)}</select></Field></div>)}
      <button type="button" onClick={() => setPoDraft({ ...poDraft, lines: [...poDraft.lines, blankPoLine()] })} className="text-sm font-bold text-blue-700">+ Add line</button>
      <div className="flex justify-end"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Save draft PO</button></div>
    </form></Modal>}
    {modal === 'receipt' && receivingOrder && <Modal title={`Receive goods · ${receivingOrder.poNumber}`} onClose={() => setModal('')}><form onSubmit={submitReceipt} className="space-y-4">
      {receivingOrder.lines.filter((line) => line.quantity > line.receivedQuantity).map((line) => <Field key={line.id} label={`${line.itemName} — ${line.quantity - line.receivedQuantity} remaining`}><input type="number" min="0" max={line.quantity - line.receivedQuantity} step="0.001" value={receiptLines[line.id] || ''} onChange={(e) => setReceiptLines({ ...receiptLines, [line.id]: e.target.value })} className="mt-1 w-full rounded-lg border p-2" /></Field>)}
      <p className="text-xs text-slate-500">Only quantities entered above will be received. Each receipt creates an immutable stock movement.</p><div className="flex justify-end"><button className="rounded-lg bg-slate-900 px-4 py-2 font-bold text-white">Record receipt</button></div>
    </form></Modal>}
  </>;
}
