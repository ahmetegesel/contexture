// The fixture run can pretend the host is Windows (POSIX_MOCK=win32), so the POSIX-only helper's
// skip path is proven on a macOS host; the setup file runs before the fixture module reads the
// platform.
if (process.env.POSIX_MOCK === 'win32' && process.platform !== 'win32') Object.defineProperty(process, 'platform', { value: 'win32' });
