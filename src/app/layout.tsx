import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { AgentationProvider } from "@/components/providers/agentation-provider";
import { QueryProvider } from "@/components/providers/query-provider";
import "./globals.css";

const interTight = localFont({
  src: "./fonts/inter-tight-latin-wght-normal.woff2",
  variable: "--font-ui-family",
  weight: "100 900",
  display: "swap",
});

const jetBrainsMono = localFont({
  src: "./fonts/jetbrains-mono-latin-wght-normal.woff2",
  variable: "--font-num-family",
  weight: "100 800",
  display: "swap",
});

const barlowCondensed = localFont({
  src: [
    {
      path: "./fonts/barlow-condensed-latin-600-normal.woff2",
      weight: "600",
      style: "normal",
    },
    {
      path: "./fonts/barlow-condensed-latin-700-normal.woff2",
      weight: "700",
      style: "normal",
    },
  ],
  variable: "--font-tk-family",
  display: "swap",
});

export const metadata: Metadata = {
  title: "Order Block · OrderBlock",
  description:
    "OBF order-block flow terminal built with Next.js, Tailwind CSS, React, and TanStack.",
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: [
    { media: "(prefers-color-scheme: dark)", color: "#07090D" },
    { media: "(prefers-color-scheme: light)", color: "#F5F6F8" },
  ],
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="en"
      data-theme="dark"
      className={`${interTight.variable} ${jetBrainsMono.variable} ${barlowCondensed.variable} h-full`}
      suppressHydrationWarning
    >
      <body className="app flush h-full">
        <QueryProvider>{children}</QueryProvider>
        <AgentationProvider />
      </body>
    </html>
  );
}
