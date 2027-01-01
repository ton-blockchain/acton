import './polyfills';

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './styles.css';

async function bootstrap() {
  const [{ default: App }, { AppProviders }] = await Promise.all([
    import('./App'),
    import('./providers/AppProviders'),
  ]);

  const savedTheme = localStorage.getItem('nft-minter:theme');
  document.documentElement.setAttribute(
    'data-theme',
    savedTheme === 'light' ? 'light' : 'dark',
  );

  const root = document.getElementById('root');
  if (!root) throw new Error('Missing #root element');

  createRoot(root).render(
    <StrictMode>
      <AppProviders>
        <App />
      </AppProviders>
    </StrictMode>,
  );
}

void bootstrap();
