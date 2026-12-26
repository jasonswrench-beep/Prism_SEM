// The Prism outline icons (24 by 24, 1.75 stroke), shared with the other Prism programs.

const P = {
  close: 'M6 6l12 12 M18 6 6 18',
  down: 'M6 9l6 6 6-6',
  check: 'M5 12l5 5 9-10',
  warn: 'M12 3l9.5 17h-19z M12 10v4 M12 17v.5',
  info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M12 11v5 M12 7.5v.5',
  opendata: 'M14 3H6v18h12V7z M14 3v4h4 M9 13l3-3 3 3 M12 10v7',
  matrix: 'M7 4H4v16h3 M17 4h3v16h-3 M9 9h.01 M15 9h.01 M9 15h.01 M15 15h.01',
};

export function Icon({ name }: { name: keyof typeof P }) {
  return (
    <svg className="i" viewBox="0 0 24 24" aria-hidden="true">
      <path d={P[name]} />
    </svg>
  );
}
