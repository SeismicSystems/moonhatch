use crate::{
    client::contract_address::ContractAddresses, contract::pair::UniswapV2Pair, error::PumpError,
};
use alloy_primitives::{Address, FixedBytes};
use alloy_provider::Provider;
use alloy_pubsub::SubscriptionStream;
use alloy_rpc_types_eth::{Filter, Header, Log};
use alloy_sol_types::SolEvent;
use alloy_transport::TransportError;
use reqwest::Url;
use seismic_alloy_network::Seismic;
use seismic_alloy_provider::SeismicUnsignedProvider;
use std::str::FromStr;

#[derive(Debug, Clone)]
pub struct PumpWsClient {
    pub ws: SeismicUnsignedProvider<Seismic>,
    ca: ContractAddresses,
}

impl PumpWsClient {
    pub async fn new(chain_id: u64) -> Result<PumpWsClient, TransportError> {
        let ws_url = std::env::var("WS_RPC_URL").expect("Missing WS_RPC_URL in .env");
        let ws_url = Url::from_str(&ws_url).expect("Invalid WS_RPC_URL");
        let ws = SeismicUnsignedProvider::new_ws(ws_url).await?;
        Ok(PumpWsClient { ws, ca: ContractAddresses::new(chain_id) })
    }

    pub async fn pump_logs(&self) -> Result<SubscriptionStream<Log>, PumpError> {
        let pump_filter = Filter::new().address(self.ca.pump);
        let sub = self.ws.subscribe_logs(&pump_filter).await?;
        Ok(sub.into_stream())
    }

    pub async fn pair_logs(
        &self,
        addresses: Vec<Address>,
    ) -> Result<SubscriptionStream<Log>, PumpError> {
        let filter = Filter::new().address(addresses).event_signature(vec![
            UniswapV2Pair::Swap::SIGNATURE_HASH,
            UniswapV2Pair::Sync::SIGNATURE_HASH,
        ]);
        let sub = self.ws.subscribe_logs(&filter).await?;
        Ok(sub.into_stream())
    }

    pub async fn blocks(&self) -> Result<SubscriptionStream<Header>, PumpError> {
        let sub = self.ws.subscribe_blocks().await?;
        Ok(sub.into_stream())
    }

    pub async fn unsubscribe(&self, sub_id: FixedBytes<32>) -> Result<(), PumpError> {
        self.ws.unsubscribe(sub_id).await?;
        Ok(())
    }
}
