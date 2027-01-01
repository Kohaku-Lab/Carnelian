// Print a receipt and catch an invalid order, with either Node binding.
const { receipt } = require(process.argv[2]);
console.log(receipt('Tea 2 150\nCafé 1 95'));
try {
    receipt('Tea 2 150\nBad');
} catch (error) {
    if (!(error instanceof Error)) throw error;
    console.log(error.message);
}
