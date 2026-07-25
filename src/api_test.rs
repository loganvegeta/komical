use reqwest;
#[tokio::main]
async fn main() {
    let url = "https://api.mangadex.org/manga?title=one%20piece&includes[]=cover_art";
    let res = reqwest::get(url).await;
    match res {
        Ok(r) => {
            println!("Status: {}", r.status());
            println!("Body: {}", r.text().await.unwrap_or_default());
        }
        Err(e) => println!("Error: {}", e),
    }
}
