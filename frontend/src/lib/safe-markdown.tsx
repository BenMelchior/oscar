import ReactMarkdown from 'react-markdown';

/** Reject javascript:, data:, and other non-http(s)/mailto link schemes (F12). */
export function safeMarkdownUrlTransform(url: string): string {
  const trimmed = url.trim();
  if (/^(https?:|mailto:)/i.test(trimmed)) {
    return trimmed;
  }
  return '';
}

export function SafeMarkdown({ children }: { children: string }) {
  return <ReactMarkdown urlTransform={safeMarkdownUrlTransform}>{children}</ReactMarkdown>;
}
