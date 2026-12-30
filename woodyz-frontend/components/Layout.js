import Head from 'next/head';
import AnnouncementBar from './AnnouncementBar';
import Header from './Header';
import Footer from './Footer';
import SupportBubble from './SupportBubble';
import { useRouter } from 'next/router';

const Layout = ({ children }) => {
  const { pathname } = useRouter();
  const isManufacturingPage = pathname === '/manufacturing' || pathname.startsWith('/manufacturing/');
  const isAdminPage = pathname === '/admin' || pathname.startsWith('/admin/');

  return (
    <div className="relative min-h-screen">
      {/* Grain texture overlay */}
      <div className="fixed inset-0 grain-bg z-[100] pointer-events-none"></div>

      <Head>
        <title>WOODYZ | Wooden Toys & Products</title>
        <meta name="description" content="WOODYZ wooden toys and products for thoughtful play." />
        <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
        <link rel="apple-touch-icon" href="/favicon.svg" />
      </Head>

      {!isManufacturingPage && !isAdminPage && <AnnouncementBar />}
      {!isManufacturingPage && !isAdminPage && <Header />}

      <main>{children}</main>

      {!isManufacturingPage && !isAdminPage && <Footer />}
      {!isAdminPage && <SupportBubble />}
    </div>
  );
};

export default Layout;
