import axios from 'axios';

export async function getAllCatalogProducts(backendUrl) {
  const products = [];
  let page = 0;
  let totalPages = 1;

  while (page < totalPages) {
    const response = await axios.get(`${backendUrl}/api/products`, {
      params: { page, size: 100 },
    });
    products.push(...(response.data.items || []));
    totalPages = response.data.totalPages;
    page += 1;
  }

  return products;
}
