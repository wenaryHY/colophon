interface Window {
  colophonInsertMarkdown?: (text: string) => void;
  turnstile?: {
    render(target: string, options: {
      sitekey: string;
      theme: string;
      callback: (token: string) => void;
      'error-callback': () => void;
    }): string;
    remove(target: string): void;
  };
}
