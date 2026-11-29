import assert from 'node:assert/strict';
import { mkdir, rm } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { Matchers, PactV4, SpecificationVersion, Verifier } from '@pact-foundation/pact';
import api from '../lib/api.js';

const testDirectory = path.dirname(fileURLToPath(import.meta.url));
const pactDirectory = path.resolve(testDirectory, '../../pacts');
const pactFile = path.join(pactDirectory, 'woodyz-frontend-woodyz-backend.json');

await mkdir(pactDirectory, { recursive: true });
await rm(pactFile, { force: true });

const pact = new PactV4({
  consumer: 'woodyz-frontend',
  provider: 'woodyz-backend',
  dir: pactDirectory,
  spec: SpecificationVersion.SPECIFICATION_VERSION_V4,
  logLevel: 'error',
});

await pact
  .addInteraction()
  .given('published products exist')
  .uponReceiving('a request to list published products')
  .withRequest('GET', '/api/products')
  .willRespondWith(200, (builder) => {
    builder.jsonBody(Matchers.eachLike({
      id: Matchers.like(1),
      name: Matchers.like('Classic Wooden Blocks'),
      price: Matchers.like(34.99),
    }));
  })
  .executeTest(async (mockServer) => {
    const originalBaseUrl = api.defaults.baseURL;
    api.defaults.baseURL = mockServer.url;
    try {
      const response = await api.get('/api/products');
      assert.equal(response.status, 200);
      assert.ok(Array.isArray(response.data));
      assert.equal(typeof response.data[0].name, 'string');
      assert.equal(typeof response.data[0].price, 'number');
      return response;
    } finally {
      api.defaults.baseURL = originalBaseUrl;
    }
  });

const providerBaseUrl = process.env.PACT_PROVIDER_URL;
if (providerBaseUrl) {
  await new Verifier({
    provider: 'woodyz-backend',
    providerBaseUrl,
    pactUrls: [pactFile],
    providerVersion: 'local',
    stateHandlers: {
      'published products exist': async () => {},
    },
    publishVerificationResult: false,
    logLevel: 'error',
  }).verifyProvider();
}

console.log(providerBaseUrl
  ? 'Pact consumer test and provider verification passed.'
  : `Pact consumer test passed; generated ${pactFile}. Set PACT_PROVIDER_URL to verify a running provider.`);
