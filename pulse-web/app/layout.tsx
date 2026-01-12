import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "PULSE | Supernova Lag Monitor",
  description: "MultiversX Consensus-Execution Lag Monitor",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <body>
        <div className="scanline fixed inset-0 pointer-events-none"></div>
        <div className="crt-flicker">
          {children}
        </div>
      </body>
    </html>
  );
}