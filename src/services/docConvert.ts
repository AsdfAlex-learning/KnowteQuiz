import type { ConvertOutcome, DocumentStatus } from '../types/docConvert';
import { apiCall, jsonPost } from './http';

/**
 * Convert a PDF/DOCX/PPTX/HTML document into a Markdown note next to its
 * source. The produced note and its `.images/` directory are plain files in the
 * vault, so the note tree picks them up on the next scan.
 */
export function convertDocument(sourcePath: string): Promise<ConvertOutcome> {
  return apiCall({
    command: 'convert_document',
    args: { sourcePath },
    path: '/api/documents/convert',
    init: jsonPost({ source_path: sourcePath }),
  });
}

/** Whether a document is converted, and whether its note is stale. */
export function getDocumentStatus(sourcePath: string): Promise<DocumentStatus> {
  const query = new URLSearchParams({ path: sourcePath });
  return apiCall({
    command: 'get_document_status',
    args: { sourcePath },
    path: `/api/documents/status?${query.toString()}`,
  });
}
