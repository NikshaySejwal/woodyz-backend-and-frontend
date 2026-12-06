import { useEffect, useState } from 'react';
import Head from 'next/head';
import AdminLayout from '../../components/admin/AdminLayout';
import LoadingScreen from '../../components/ui/LoadingScreen';
import api from '../../lib/api';
import { useAuthGuard } from '../../hooks/useAuthGuard';
import { formatCurrency } from '../../lib/currency';

export default function AdminAnalytics() {
  const { isReady: authReady } = useAuthGuard({ requiredRole: ['ADMIN', 'SUPER_ADMIN'], redirectTo: '/' });
  const [stats, setStats] = useState(null);
  const [recentOrders, setRecentOrders] = useState([]);
  const [loadError, setLoadError] = useState('');
  const [fetching, setFetching] = useState(true);

  useEffect(() => {
    if (!authReady) return;
    fetchStats();
  }, [authReady]);

  const fetchStats = async () => {
    setLoadError('');
    try {
      const [summaryResponse, ordersResponse] = await Promise.all([
        api.get('/api/analytics/summary'),
        api.get('/api/orders', { params: { page: 0, size: 5 } }),
      ]);
      setStats(summaryResponse.data);
      setRecentOrders(ordersResponse.data.items || []);
    } catch (error) {
      console.error('Failed to fetch stats', error);
      setLoadError('Analytics could not be loaded. Please try again.');
    } finally {
      setFetching(false);
    }
  };

  if (fetching) return <LoadingScreen icon="ph:chart-line-up-bold" message="Gathering Insights..." />;

  return (
    <>
      <Head>
        <title>Analytics | WOODYZ Admin</title>
      </Head>

      <AdminLayout activeTab="analytics">
        <main>
          <header className="mb-12">
            <h1 className="font-display text-5xl font-black text-3d mb-2">Platform Performance</h1>
            <p className="text-lg font-bold text-charcoal/40">Database totals and recent order records.</p>
          </header>

          {loadError && <p role="alert" className="mb-6 rounded-xl border-2 border-red-200 bg-red-50 p-4 font-bold text-red-800">{loadError}<button type="button" onClick={fetchStats} className="ml-3 underline">Retry</button></p>}

          {/* Stats Grid */}
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-8 mb-12">
            <div className="bg-white border-4 border-charcoal rounded-[32px] p-8 shadow-[8px_8px_0px_0px_#3A322B]">
              <div className="w-12 h-12 bg-sage/10 rounded-2xl flex items-center justify-center mb-6">
                <iconify-icon icon="ph:currency-dollar-bold" class="text-2xl text-sage"></iconify-icon>
              </div>
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Revenue</p>
              <p className="text-4xl font-black text-charcoal">{formatCurrency(stats?.totalRevenue || 0)}</p>
            </div>

            <div className="bg-white border-4 border-charcoal rounded-[32px] p-8 shadow-[8px_8px_0px_0px_#3A322B]">
              <div className="w-12 h-12 bg-orange/10 rounded-2xl flex items-center justify-center mb-6">
                <iconify-icon icon="ph:package-bold" class="text-2xl text-orange"></iconify-icon>
              </div>
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Orders</p>
              <p className="text-4xl font-black text-charcoal">{stats?.totalOrders ?? 0}</p>
            </div>

            <div className="bg-white border-4 border-charcoal rounded-[32px] p-8 shadow-[8px_8px_0px_0px_#3A322B]">
              <div className="w-12 h-12 bg-cedar/10 rounded-2xl flex items-center justify-center mb-6">
                <iconify-icon icon="ph:cube-bold" class="text-2xl text-cedar"></iconify-icon>
              </div>
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Product Count</p>
              <p className="text-4xl font-black text-charcoal">{stats?.totalProducts ?? 0}</p>
            </div>

            <div className="bg-white border-4 border-charcoal rounded-[32px] p-8 shadow-[8px_8px_0px_0px_#3A322B]">
              <div className="w-12 h-12 bg-maple/10 rounded-2xl flex items-center justify-center mb-6">
                <iconify-icon icon="ph:star-fill" class="text-2xl text-maple"></iconify-icon>
              </div>
              <p className="text-xs font-black uppercase tracking-widest text-charcoal/40 mb-1">Total Reviews</p>
              <p className="text-4xl font-black text-charcoal">{stats?.totalReviews ?? 0}</p>
            </div>
          </div>

          <div className="bg-white border-4 border-charcoal rounded-[40px] p-8 shadow-[10px_10px_0px_0px_#3A322B]">
            <h3 className="font-display text-2xl font-black mb-6">Recent orders</h3>
            {recentOrders.length ? (
              <ul className="divide-y divide-charcoal/10">
                {recentOrders.map((order) => (
                  <li key={order.id} className="flex flex-wrap items-center justify-between gap-3 py-4">
                    <span className="font-bold">Order #{order.id}</span>
                    <span className="text-sm font-semibold text-charcoal/60">{order.status || 'Status unavailable'}</span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm font-bold text-charcoal/50">No orders have been recorded.</p>
            )}
          </div>
        </main>
      </AdminLayout>
    </>
  );
}
