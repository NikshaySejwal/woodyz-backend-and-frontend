import App from 'next/app';
import '../styles/globals.css';
import Layout from '../components/Layout';
import { AuthProvider } from '../context/AuthContext';
import { CartProvider } from '../context/CartContext';
import { ToastProvider } from '../context/ToastContext';
import CookieConsent from '../components/CookieConsent';
import { useEffect } from 'react';
import { useRouter } from 'next/router';
import * as gtag from '../utils/gtag';
import { captureUtmParams } from '../utils/utm';

// Side-effect: initializes Sentry when NEXT_PUBLIC_SENTRY_DSN is set
import '../utils/sentry';

function MyApp({ Component, pageProps }) {
  const router = useRouter();

  // Capture UTM attribution params on landing
  useEffect(() => {
    captureUtmParams();
  }, [router.asPath]);

  // GA4 page-view tracking (environment-gated: no-op when env var is missing)
  useEffect(() => {
    const handleRouteChange = (url) => gtag.pageview(url);
    router.events.on('routeChangeComplete', handleRouteChange);
    return () => router.events.off('routeChangeComplete', handleRouteChange);
  }, [router.events]);

  return (
    <ToastProvider>
      <AuthProvider>
        <CartProvider>
          <Layout>
            <Component {...pageProps} />
            {!router.pathname.startsWith('/admin') && <CookieConsent />}
          </Layout>
        </CartProvider>
      </AuthProvider>
    </ToastProvider>
  );
}

// Workaround for @aws-amplifygen3/adapter-nextjs 1.1.1 + Next.js 16.4.6 Pages Router:
// prerendered static pages are emitted extensionless into .amplify/static and served
// as application/octet-stream (aborting direct browser navigation). Disabling Automatic
// Static Optimization keeps every page route SSR (text/html; charset=utf-8).
MyApp.getInitialProps = async (appContext) => {
  const appProps = await App.getInitialProps(appContext);
  return { ...appProps };
};

export default MyApp;
