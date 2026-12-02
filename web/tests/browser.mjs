import puppeteer from "puppeteer-core";

const [siteUrl, bookPath] = process.argv.slice(2);
const browser = await puppeteer.launch({
  executablePath: process.env.CHROME_PATH,
  args: ["--no-sandbox"],
});
try {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await page.goto(`${siteUrl}/convert/`, { waitUntil: "networkidle0" });
  const input = await page.$("#files");
  await input.uploadFile(bookPath);
  await page.waitForSelector(".queue-item.done, .queue-item.failed", { timeout: 180_000 });
  const result = await page.$eval(".queue-item", (item) => ({
    done: item.classList.contains("done"),
    status: item.querySelector(".queue-status").textContent,
    download: item.querySelector("a[download]")?.getAttribute("download") ?? null,
  }));
  const cores = await page.evaluate(() => navigator.hardwareConcurrency);
  console.log(JSON.stringify({ ...result, cores, errors }));
  if (!result.done || !result.download || errors.length) process.exit(1);
} finally {
  await browser.close();
}
