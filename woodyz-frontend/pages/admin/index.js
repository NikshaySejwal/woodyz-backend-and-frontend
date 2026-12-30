import { useEffect, useState } from 'react';
import Head from 'next/head';
import { useRouter } from 'next/router';
import AdminLayout from '../../components/admin/AdminLayout';
import api from '../../lib/api';
import { resolveAssetUrl } from '../../lib/api';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import { formatCurrency } from '../../lib/currency';
import DataTable from '../../components/admin/DataTable';
import ConfirmModal from '../../components/ui/ConfirmModal';
import { useToast } from '../../context/ToastContext';

const createProductDraft = () => ({
  name: 'Draft product - replace before publishing',
  description: 'Draft placeholder. Replace with verified product details before publishing.',
  price: '0',
  category: '',
  imageUrl: '',
  published: false,
  stockQuantity: '',
});

export default function AdminDashboard() {
  const { isReady: authReady } = useAuthGuard({ requiredRole: ['ADMIN', 'SUPER_ADMIN'], redirectTo: '/' });
  const { showToast } = useToast();
  const router = useRouter();
  const [products, setProducts] = useState([]);
  const [productPage, setProductPage] = useState(0);
  const [productPageInfo, setProductPageInfo] = useState({ totalElements: 0, totalPages: 0 });
  const [fetching, setFetching] = useState(true);
  const [stats, setStats] = useState(null);
  const [isModalOpen, setIsModalOpen] = useState(false);
  const [imageFile, setImageFile] = useState(null);
  const [newProduct, setNewProduct] = useState(createProductDraft);
  const [fetchError, setFetchError] = useState('');
  const [publicationFilter, setPublicationFilter] = useState('');
  const [actionMessage, setActionMessage] = useState(null);
  const [confirmState, setConfirmState] = useState({ isOpen: false, ids: [], label: '' });
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (!authReady) return;
    fetchData(productPage);
  }, [authReady, productPage]);

  useEffect(() => {
    if (router.query.create === 'product') {
      setNewProduct(createProductDraft());
      setImageFile(null);
      setIsModalOpen(true);
    }
  }, [router.query.create]);

  const fetchData = async (page = productPage) => {
    setFetching(true);
    setFetchError('');
    try {
      const [productsRes, statsRes] = await Promise.all([
        api.get('/api/products/admin', { params: { page, size: 25 } }),
        api.get('/api/analytics/summary')
      ]);
      setProducts(productsRes.data.items || []);
      setProductPageInfo(productsRes.data);
      setStats(statsRes.data);
    } catch (error) {
      console.error('Failed to fetch data', error);
      setFetchError('Product or analytics data could not be loaded.');
    } finally {
      setFetching(false);
    }
  };

  const handleBulkDelete = (selectedProducts) => {
    setConfirmState({
      isOpen: true,
      ids: selectedProducts.map((product) => product.id),
      label: `${selectedProducts.length} selected product(s)`,
    });
  };

  const handleDelete = (id) => {
    setConfirmState({
      isOpen: true,
      ids: [id],
      label: 'this product',
    });
  };

  const executeConfirmedDelete = async () => {
    setDeleting(true);
    try {
      await Promise.all(confirmState.ids.map((id) => api.delete(`/api/products/${id}`)));
      const text = confirmState.ids.length === 1
        ? 'Product deleted.'
        : `${confirmState.ids.length} product(s) deleted.`;
      setActionMessage({ type: 'success', text });
      showToast(text, 'success');
      await fetchData(productPage);
    } catch (error) {
      const text = error.response?.data?.message || 'Product(s) could not be deleted. Review the list and try again.';
      setActionMessage({ type: 'error', text });
      showToast(text, 'error');
      await fetchData(productPage);
    } finally {
      setDeleting(false);
      setConfirmState({ isOpen: false, ids: [], label: '' });
    }
  };

  const handleAddProduct = async (e) => {
    e.preventDefault();
    try {
      let imageUrl = newProduct.imageUrl;
      if (imageFile) {
        const formData = new FormData();
        formData.append('file', imageFile);
        const uploadResponse = await api.post('/api/products/images', formData);
        imageUrl = uploadResponse.data.imageUrl;
      }
      const payload = {
        ...newProduct,
        imageUrl,
        price: parseFloat(newProduct.price),
        stockQuantity: newProduct.stockQuantity === '' ? null : Number(newProduct.stockQuantity),
        published: newProduct.published !== false,
      };
      
      if (newProduct.id) {
        await api.put(`/api/products/${newProduct.id}`, payload);
        showToast('Product updated.', 'success');
      } else {
        await api.post('/api/products/', payload);
        showToast('Product saved.', 'success');
      }
      await fetchData(productPage);
      
      setIsModalOpen(false);
      setImageFile(null);
      setNewProduct(createProductDraft());
    } catch (error) {
      const responseMessage = error.response?.data?.message
        || (typeof error.response?.data === 'string' ? error.response.data : null);
      showToast(responseMessage || 'Failed to save product', 'error');
    }
  };

  return (
    <>
      <Head>
        <title>Admin Dashboard | WOODYZ Admin</title>
      </Head>

      <AdminLayout activeTab="products">
        <main>
          <header className="flex flex-col md:flex-row md:items-center justify-between gap-6 mb-12">
            <div>
              <h1 className="font-display text-5xl font-black text-3d mb-2">Inventory Management</h1>
              <p className="text-lg font-bold text-charcoal/40">Manage your handcrafted treasures and stock levels.</p>
            </div>
            <button
              onClick={() => {
                setNewProduct(createProductDraft());
                setImageFile(null);
                setIsModalOpen(true);
              }}
              className="btn-pop bg-maple text-charcoal border-4 border-charcoal px-8 py-4 rounded-2xl font-black text-sm uppercase tracking-widest flex items-center gap-3"
            >
              <iconify-icon icon="ph:plus-bold"></iconify-icon>
              Add Draft Product
            </button>
          </header>

          {/* Stats Bar */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-8 mb-12">
            <div className="bg-white border-4 border-charcoal rounded-3xl p-6 shadow-[6px_6px_0px_0px_#3A322B]">
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Products</p>
              <p className="text-4xl font-black text-cedar">{productPageInfo.totalElements}</p>
            </div>
            <div className="bg-white border-4 border-charcoal rounded-3xl p-6 shadow-[6px_6px_0px_0px_#3A322B]">
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Revenue</p>
              <p className="text-4xl font-black text-orange">{formatCurrency(stats?.totalRevenue || 0)}</p>
            </div>
            <div className="bg-white border-4 border-charcoal rounded-3xl p-6 shadow-[6px_6px_0px_0px_#3A322B]">
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Orders</p>
              <p className="text-4xl font-black text-sage">{stats?.totalOrders}</p>
            </div>
          </div>

          <DataTable
            rows={products}
            loading={fetching}
            error={fetchError}
            onRetry={() => fetchData(productPage)}
            emptyMessage="No products found."
            pagination={{
              page: productPage,
              totalPages: productPageInfo.totalPages,
              totalElements: productPageInfo.totalElements,
              onPageChange: setProductPage,
            }}
            bulkActions={[{ label: 'Delete selected', onClick: handleBulkDelete }]}
            filters={[{
              key: 'published',
              label: 'Publication',
              value: publicationFilter,
              options: [{ value: 'published', label: 'Published' }, { value: 'draft', label: 'Draft' }],
              onChange: setPublicationFilter,
              matches: (product, value) => (product.published === false ? 'draft' : 'published') === value,
            }]}
            columns={[
              { key: 'name', label: 'Product', searchValue: (product) => `${product.name} ${product.description || ''}`, render: (product) => <div className="flex items-center gap-3"><div className="flex h-10 w-10 items-center justify-center overflow-hidden rounded-lg bg-slate-100">{product.imageUrl ? <img src={resolveAssetUrl(product.imageUrl)} alt="" className="h-full w-full object-cover" /> : <iconify-icon icon="ph:cube-bold" class="text-xl text-slate-400" />}</div><div><p className="font-bold text-slate-900">{product.name}</p><p className="max-w-xs truncate text-xs text-slate-500">{product.description}</p></div></div> },
              { key: 'price', label: 'Price', render: (product) => <span className="font-semibold">{formatCurrency(product.price)}</span> },
              { key: 'stockQuantity', label: 'Stock', render: (product) => product.stockQuantity == null ? 'Not tracked' : product.stockQuantity },
              { key: 'category', label: 'Category', render: (product) => product.category || 'Uncategorized' },
              { key: 'published', label: 'Status', render: (product) => <span className={`rounded-full px-2.5 py-1 text-xs font-bold ${product.published === false ? 'bg-amber-50 text-amber-800' : 'bg-emerald-50 text-emerald-800'}`}>{product.published === false ? 'Draft' : 'Published'}</span> },
              { key: 'actions', label: 'Actions', sortable: false, render: (product) => <div className="flex gap-2"><button type="button" onClick={() => { setNewProduct({ ...product, price: String(product.price), published: product.published !== false }); setImageFile(null); setIsModalOpen(true); }} className="rounded-lg px-2 py-1 font-bold text-slate-700 hover:bg-slate-100">Edit</button><button type="button" onClick={() => handleDelete(product.id)} className="rounded-lg px-2 py-1 font-bold text-red-700 hover:bg-red-50">Delete</button></div> },
            ]}
          />
          {actionMessage && <p role={actionMessage.type === 'error' ? 'alert' : 'status'} className={`mt-4 rounded-xl border px-4 py-3 text-sm font-bold ${actionMessage.type === 'error' ? 'border-red-200 bg-red-50 text-red-800' : 'border-emerald-200 bg-emerald-50 text-emerald-800'}`}>{actionMessage.text}</p>}
        </main>

        {/* Add/Edit Product Modal */}
        {isModalOpen && (
          <div className="fixed inset-0 z-50 flex items-center justify-center p-6 bg-charcoal/40 backdrop-blur-sm overflow-y-auto">
            <div className="relative w-full max-w-2xl my-auto">
              <div className="absolute -inset-3 bg-maple rounded-[48px] border-4 border-charcoal -rotate-2 -z-10 shadow-[10px_10px_0px_0px_#3A322B]"></div>
              <div className="bg-white border-4 border-charcoal rounded-[40px] p-8 lg:p-10">
                <div className="flex justify-between items-center mb-8">
                  <h2 className="font-display text-3xl font-black">
                    {newProduct.id ? 'Update Product' : 'Create Product Draft'}
                  </h2>
                  <button onClick={() => {
                    setIsModalOpen(false);
                    setNewProduct(createProductDraft());
                    setImageFile(null);
                  }} className="text-3xl hover:text-cedar transition-colors">
                    <iconify-icon icon="ph:x-bold"></iconify-icon>
                  </button>
                </div>
                
                <form onSubmit={handleAddProduct} className="grid md:grid-cols-2 gap-6">
                  <div className="md:col-span-2">
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Product Name</label>
                    <input 
                      type="text" 
                      required 
                      value={newProduct.name}
                      onChange={(e) => setNewProduct({...newProduct, name: e.target.value})}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold" 
                      placeholder="e.g. Magic Wand"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Price (INR)</label>
                    <input 
                      type="number" 
                      step="0.01" 
                      required 
                      min={newProduct.published ? '0.01' : '0'}
                      value={newProduct.price}
                      onChange={(e) => setNewProduct({...newProduct, price: e.target.value})}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold" 
                      placeholder="0.00"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Category</label>
                    <input
                      type="text"
                      value={newProduct.category}
                      onChange={(e) => setNewProduct({...newProduct, category: e.target.value})}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold"
                      placeholder="Enter the approved product category"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Stock quantity (optional)</label>
                    <input
                      type="number"
                      min="0"
                      step="1"
                      value={newProduct.stockQuantity ?? ''}
                      onChange={(e) => setNewProduct({ ...newProduct, stockQuantity: e.target.value })}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold"
                      placeholder="Leave blank if untracked"
                    />
                  </div>
                  <div className="md:col-span-2">
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Upload Image</label>
                    <input
                      type="file"
                      accept="image/jpeg,image/png,image/gif"
                      onChange={(e) => setImageFile(e.target.files?.[0] || null)}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold"
                    />
                    <label className="block text-xs font-black uppercase tracking-widest mt-4 mb-2 opacity-50">Or Image URL</label>
                    <input 
                      type="text" 
                      value={newProduct.imageUrl}
                      onChange={(e) => setNewProduct({...newProduct, imageUrl: e.target.value})}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold" 
                      placeholder="/images/example.png"
                    />
                  </div>
                  <div className="md:col-span-2">
                    <label className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Description</label>
                    <textarea 
                      required 
                      value={newProduct.description}
                      onChange={(e) => setNewProduct({...newProduct, description: e.target.value})}
                      className="w-full px-6 py-4 rounded-2xl border-3 border-charcoal bg-cream font-bold h-24" 
                      placeholder="Tell us about this treasure..."
                    />
                  </div>
                  <div className="md:col-span-2 rounded-2xl border-2 border-charcoal/10 bg-cream p-4">
                    <label className="flex items-center gap-3 font-black">
                      <input
                        type="checkbox"
                        checked={newProduct.published !== false}
                        onChange={(event) => setNewProduct({
                          ...newProduct,
                          published: event.target.checked,
                        })}
                        className="h-5 w-5 accent-sage"
                      />
                      Publish in storefront
                    </label>
                    {newProduct.published === false && (
                      <p className="mt-2 text-sm font-bold text-charcoal/60">
                        This draft is visible only in Admin. Add verified details before publishing.
                      </p>
                    )}
                  </div>
                  <button type="submit" className="md:col-span-2 btn-pop bg-cedar text-white border-4 border-charcoal px-8 py-5 rounded-[24px] font-black text-lg uppercase tracking-widest mt-4">
                    {newProduct.published === false ? 'Save Draft' : newProduct.id ? 'Update Product' : 'Publish Product'}
                  </button>
                </form>
              </div>
            </div>
          </div>
        )}
        <ConfirmModal
          isOpen={confirmState.isOpen}
          title="Delete product"
          message={`Are you sure you want to delete ${confirmState.label}? This action cannot be undone.`}
          confirmLabel="Delete"
          danger
          loading={deleting}
          onConfirm={executeConfirmedDelete}
          onCancel={() => setConfirmState({ isOpen: false, ids: [], label: '' })}
        />
      </AdminLayout>
    </>
  );
}

// Force SSR so Amplify Gen 3's Next.js adapter does not emit an extensionless
// static file at .amplify/static/admin that collides with the .amplify/static/admin/ directory.
export async function getServerSideProps() {
  return { props: {} };
}
