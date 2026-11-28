// bun run build:native: builds the native ctx and places it at each replaced path, as the
// suite's global setup does before any test
import { buildNative } from './native';

buildNative();
