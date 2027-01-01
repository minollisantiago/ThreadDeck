import type { PublishedMessage } from '../../shared/chat'
import { publishedMarkdown as extract } from '../../shared/published-markdown'

export const publishedMarkdown: (messages: PublishedMessage[]) => string = extract
