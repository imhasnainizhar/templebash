import type { Metadata, Viewport } from 'next';
import { JetBrains_Mono } from 'next/font/google';
import type { ReactNode } from 'react';
import { DEFAULT_THEME, PALETTES, themeCss } from '../lib/themes.ts';
import './globals.css';

// The fallback must be monospace too: the default one is proportional and would break the grid while loading.
const mono = JetBrains_Mono({
  subsets: ['latin'],
  display: 'swap',
  variable: '--font-mono',
  adjustFontFallback: false,
  fallback: ['ui-monospace', 'monospace'],
});

const title = 'templebash: a terminal you can make beautiful';
const description =
  'A free, open source terminal app for Linux, Windows and macOS. Make it beautiful without editing config files.';

export const metadata: Metadata = {
  title,
  description,
  openGraph: { type: 'website', siteName: 'templebash', title, description },
};

export const viewport: Viewport = {
  themeColor: PALETTES[DEFAULT_THEME].bg,
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    // The client changes data-theme on /theme.
    <html lang="en" data-theme={DEFAULT_THEME} className={mono.variable} suppressHydrationWarning>
      <head>
        <style dangerouslySetInnerHTML={{ __html: themeCss() }} />
      </head>
      <body>{children}</body>
    </html>
  );
}
