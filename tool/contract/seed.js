// The library of the contract test, written straight into the database and the storage of the api:
// its own uploads hand the images to a worker that is not part of this stack. It runs inside the
// image of the api, which has the two clients. The ids are fixed: the test names them.
const { S3Client, CreateBucketCommand, PutBucketPolicyCommand, PutObjectCommand } = require('@aws-sdk/client-s3');
const { createConnection } = require('mysql2/promise');
const sharp = require('sharp');

const SECRET = process.env.SECRET;
const DATE = '2026-01-02 03:04:05.678';
const id = (kind, number) => `0199${kind}-0000-7000-8000-${String(number).padStart(12, '0')}`;
const BOOK = id('aaaa', 1);
const CLOSED = id('aaaa', 2);

const image = (width, height, colour) =>
	sharp({ create: { width, height, channels: 3, background: colour } }).webp().toBuffer();

async function files() {
	// Incompressible and larger than one read, so that a download can stop in the middle of it.
	const body = Buffer.alloc(600_000);
	for (let at = 0, next = 1; at < body.length; at += 1) {
		next = (next * 48271) % 2147483647;
		body[at] = next & 255;
	}
	return {
		'ab/cover.webp': ['image/webp', await image(900, 1200, '#336699')],
		'ab/cover-600.webp': ['image/webp', await image(600, 800, '#336699')],
		'ab/one.webp': ['image/webp', await image(800, 1200, '#aa3333')],
		'ab/two.webp': ['image/webp', await image(800, 1100, '#33aa33')],
		'ab/book.pdf': ['application/pdf', Buffer.concat([Buffer.from('%PDF-1.7\n'), body])],
		'ab/book.epub': ['application/epub+zip', Buffer.concat([Buffer.from('PK\x03\x04'), body])],
	};
}

async function store(all) {
	const client = new S3Client({
		endpoint: 'http://storage:9000',
		region: 'us-east-1',
		forcePathStyle: true,
		credentials: { accessKeyId: 'contract', secretAccessKey: SECRET },
	});
	for (const bucket of ['books', 'users', 'processing', 'system', 'gatuno-files']) {
		await client.send(new CreateBucketCommand({ Bucket: bucket }));
		const read = { Effect: 'Allow', Principal: '*', Action: ['s3:GetObject'], Resource: [`arn:aws:s3:::${bucket}/*`] };
		const Policy = JSON.stringify({ Version: '2012-10-17', Statement: [read] });
		await client.send(new PutBucketPolicyCommand({ Bucket: bucket, Policy }));
	}
	for (const [Key, [ContentType, Body]] of Object.entries(all)) {
		await client.send(new PutObjectCommand({ Bucket: 'books', Key, Body, ContentType }));
	}
}

async function fill(all) {
	const db = await createConnection({ host: 'mysql', user: 'gatuno', password: SECRET, database: 'gatuno' });
	const put = (table, row) => db.query('INSERT INTO ?? SET ?', [table, row]);
	const metadata = (key, width, height) =>
		JSON.stringify({ width, height, sizeBytes: all[key][1].length, mimeType: 'image/webp', blurHash: 'LEHV6nWB2yk8pyo0adR*.7kCMdnj', dominantColor: '#336699', pHash: 'a1b2c3d4e5f60718', entropy: 1.25, formatOrigin: 'webp' });
	const dated = { createdAt: DATE, updatedAt: DATE };

	const book = { type: 'manga', publicationStatus: 'ONGOING', originalLanguageCode: 'ja', ...dated };
	await put('books', { ...book, id: BOOK, title: 'The open book', publication: 2001, totalChapters: 5 });
	await put('books', { ...book, id: CLOSED, title: 'The closed book', publication: 2002, totalChapters: 1 });
	await put('tags', { id: id('bbbb', 1), name: 'Action', description: 'Fights', altNames: JSON.stringify([{ name: 'Ação', languageCode: 'pt-BR' }]) });
	await put('tags', { id: id('bbbb', 2), name: 'Drama' });
	await put('authors', { id: id('cccc', 1), name: 'Ann Author', ...dated });
	await put('books_tags_tags', { booksId: BOOK, tagsId: id('bbbb', 1) });
	await put('books_authors_authors', { booksId: BOOK, authorsId: id('cccc', 1) });
	await put('book_descriptions', { id: id('dddd', 1), description: 'A book for the test.', languageCode: 'pt-BR', bookId: BOOK });
	await put('sensitive_content', { id: id('eeee', 1), name: 'gore', weight: 99 });
	await put('books_sensitive_content_sensitive_content', { booksId: CLOSED, sensitiveContentId: id('eeee', 1) });
	await put('covers', {
		id: id('ffff', 1), title: 'Cover', url: 'ab/cover.webp', selected: 1, index: 0, bookId: BOOK,
		metadata: metadata('ab/cover.webp', 900, 1200),
		variants: JSON.stringify([{ width: 600, path: 'ab/cover-600.webp', metadata: JSON.parse(metadata('ab/cover-600.webp', 600, 800)) }]),
	});

	const chapter = (number, row) =>
		put('chapters', { id: id('1111', number), title: `Chapter ${number}`, index: number, bookId: BOOK, languageCode: 'pt-BR', scrapingStatus: 'ready', ...dated, ...row });
	await chapter(1, { contentType: 'image' });
	await chapter(2, { contentType: 'text', content: '# Hello\n\nA *text* chapter.', contentFormat: 'markdown', index: 2.5 });
	await chapter(3, { contentType: 'document', documentPath: 'ab/book.pdf', documentFormat: 'pdf' });
	await chapter(4, { contentType: 'document', documentPath: 'ab/book.epub', documentFormat: 'epub', title: null });
	await chapter(5, { contentType: 'image', scrapingStatus: 'process' });
	await chapter(6, { contentType: 'text', content: 'Closed.', contentFormat: 'plain', bookId: CLOSED });
	await put('pages', { index: 0, path: 'ab/one.webp', chapterId: id('1111', 1), metadata: metadata('ab/one.webp', 800, 1200) });
	await put('pages', { index: 1, path: 'ab/two.webp', chapterId: id('1111', 1), metadata: metadata('ab/two.webp', 800, 1100) });
	await put('pages', { index: 2, path: 'ab/one.webp', chapterId: id('1111', 1), metadata: metadata('ab/one.webp', 800, 1200) });
	await db.end();
}

(async () => {
	const all = await files();
	await store(all);
	await fill(all);
})().catch((error) => {
	console.error('contract: the library could not be written:', error.message);
	process.exit(1);
});
