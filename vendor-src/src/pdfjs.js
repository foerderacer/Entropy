import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
pdfjs.GlobalWorkerOptions.workerSrc = 'vendor/pdf.worker.min.mjs';
window.EntropyVendor = window.EntropyVendor || {};
window.EntropyVendor.pdfjs = pdfjs;
