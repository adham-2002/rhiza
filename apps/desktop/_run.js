
const fs = require('node:fs');
const expr = fs.readFileSync('apps/desktop/_step.js', 'utf8');
process.argv[2] = expr;
require('./apps/desktop/cdp-eval.js');
